// /api/voice streams PCM both ways alongside AmphionLive captions and agent status.

import type { Shown } from "#lib/domain/shown.ts";
import { PcmPlayer } from "#lib/domain/audio.ts";
import { chat } from "#lib/stores/chat.svelte.ts";
import readyCueUrl from "./ready.mp3";
import { captureMicrophone, prepareCapture } from "#lib/domain/microphone.ts";

/** `starting`: the gateway is waiting for the voice session to be ready. */
export type CallState = "idle" | "connecting" | "starting" | "live" | "ended";

export interface Caption {
  id: number;
  role: "user" | "assistant";
  line?: number;
  text: string;
  done: boolean;
}

/** Work the assistant handed to the agent during this call. */
export interface VoiceRequest {
  id: number;
  text: string;
  state: "queued" | "working" | "done" | "failed" | "stopped";
}

interface ServerEvent {
  type:
    | "starting"
    | "session.ready"
    | "user.text"
    | "user.revised"
    | "reply.started"
    | "reply.text"
    | "reply.done"
    | "audio.end"
    | "yield"
    | "requests"
    | "error";
  text?: string;
  delta?: string;
  final?: boolean;
  line?: number;
  id?: string;
  items?: VoiceRequest[];
  code?: string;
  message?: string;
}

const MAX_CAPTIONS = 8;

// Safari's Audio Session API: "play-and-record" keeps output on the
// loudspeaker while the microphone is open.
type AudioSessionNavigator = Navigator & { audioSession?: { type: string } };

async function loadCue(ctx: AudioContext): Promise<AudioBuffer | null> {
  try {
    const res = await fetch(readyCueUrl);
    return await ctx.decodeAudioData(await res.arrayBuffer());
  } catch {
    return null;
  }
}

class Voice {
  state = $state<CallState>("idle");
  error = $state("");
  muted = $state(false);
  userSpeaking = $state(false);
  assistantSpeaking = $state(false);
  requests = $state<VoiceRequest[]>([]);
  captions = $state<Caption[]>([]);

  private ctx: AudioContext | null = null;
  private stream: MediaStream | null = null;
  private capture: ReturnType<typeof captureMicrophone> | null = null;
  private player: PcmPlayer | null = null;
  private output: GainNode | null = null;
  private audio: HTMLAudioElement | null = null;
  private readyCue: Promise<AudioBuffer | null> | null = null;
  private cueGain: GainNode | null = null;
  private ws: WebSocket | null = null;
  private nextId = 0;
  /** The reply to confirm to the engine once all of it has played. */
  private ending: string | undefined;
  /** How many views the agent had shown before this call. */
  private shownBefore = $state(0);

  get active() {
    return this.state !== "idle";
  }

  /** The last items the agent showed during this call. */
  get shown(): Shown | undefined {
    return chat.shown.length > this.shownBefore ? chat.shown.at(-1) : undefined;
  }

  /** Starts a call. Call it from a user gesture: iOS only unlocks audio there. */
  async start() {
    if (this.state !== "idle") return;
    this.state = "connecting";
    this.error = "";
    this.captions = [];
    this.requests = [];
    this.shownBefore = chat.shown.length;
    this.muted = this.userSpeaking = this.assistantSpeaking = false;

    // Select the iOS audio route before opening the context inside the gesture.
    const session = (navigator as AudioSessionNavigator).audioSession;
    if (session) session.type = "play-and-record";
    const ctx = new AudioContext({ latencyHint: "interactive" });
    this.ctx = ctx;
    const prepared = prepareCapture(ctx);
    this.readyCue = loadCue(ctx);

    try {
      const [stream] = await Promise.all([
        navigator.mediaDevices.getUserMedia({
          audio: {
            echoCancellation: true,
            noiseSuppression: true,
            autoGainControl: true,
            channelCount: 1,
          },
        }),
        prepared,
      ]);
      if (this.ctx !== ctx) {
        for (const t of stream.getTracks()) t.stop();
        return;
      }
      this.stream = stream;
      this.setupAudio(ctx, stream);
      this.connect();
    } catch (err) {
      this.fail(
        err instanceof DOMException && err.name === "NotAllowedError"
          ? "Microphone access was denied."
          : "Could not start the call.",
      );
    }
  }

  /** Ends the call and releases the microphone. */
  stop() {
    this.teardown();
    this.state = "idle";
  }

  toggleMute() {
    this.muted = !this.muted;
    this.capture?.mute(this.muted);
  }

  private setupAudio(ctx: AudioContext, stream: MediaStream) {
    this.capture = captureMicrophone(
      ctx,
      stream,
      (pcm) => {
        if (this.state === "live" && this.ws?.readyState === WebSocket.OPEN) {
          this.ws.send(pcm);
        }
      },
      () => this.fail("The microphone was disconnected."),
    );

    // An idle GainNode stops producing frames between the cue and speech.
    // Render real silence so the inline iOS loudspeaker stream stays clocked.
    const output = ctx.createGain();
    const silence = ctx.createConstantSource();
    silence.offset.value = 0;
    silence.connect(output);
    silence.start();
    const out = ctx.createMediaStreamDestination();
    output.connect(out);
    const audio = new Audio();
    audio.setAttribute("playsinline", "");
    audio.autoplay = true;
    audio.srcObject = out.stream;
    const cue = this.readyCue;
    this.readyCue = audio.play().then(
      () => cue,
      () => null,
    );
    this.player = new PcmPlayer({
      output,
      sampleRate: 48000,
      lead: 0.1,
      onIdle: () => this.confirmPlayed(),
    });
    this.output = output;
    this.audio = audio;

    for (const track of stream.getAudioTracks()) {
      track.onended = () => this.fail("The microphone was disconnected.");
    }
    // Interruptions (calls, Siri) and backgrounding suspend the context;
    // resume as soon as the page is usable again.
    ctx.onstatechange = () => {
      if (ctx.state !== "running" && document.visibilityState === "visible") {
        ctx.resume().catch(() => {});
      }
    };
    document.addEventListener("visibilitychange", this.onVisible);
  }

  private onVisible = () => {
    if (
      document.visibilityState === "visible" &&
      this.ctx?.state !== "running"
    ) {
      this.ctx?.resume().catch(() => {});
      this.audio?.play().catch(() => {});
    }
  };

  private connect() {
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${location.host}/api/voice`);
    ws.binaryType = "arraybuffer";
    this.ws = ws;
    ws.onmessage = (e) => {
      if (this.ws !== ws) return;
      if (e.data instanceof ArrayBuffer) {
        // Speech takes priority, even if the cue is still loading or playing.
        this.readyCue = null;
        if (this.cueGain) {
          const gain = this.cueGain;
          gain.gain.setTargetAtTime(0, gain.context.currentTime, 0.005);
          this.cueGain = null;
        }
        this.player?.push(new Uint8Array(e.data));
      } else {
        this.handle(JSON.parse(e.data) as ServerEvent);
      }
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.state === "connecting")
        this.fail("Could not reach the voice server.");
      else if (this.state === "starting")
        this.fail("The voice engine could not start.");
      else if (this.state === "live") this.fail("The call ended.");
    };
  }

  private handle(e: ServerEvent) {
    switch (e.type) {
      case "starting":
        if (this.state === "connecting") this.state = "starting";
        break;
      case "session.ready":
        this.state = "live";
        void this.playReadyCue();
        break;
      case "user.text":
        this.userSpeaking = !e.final;
        this.caption("user", e, Boolean(e.final));
        break;
      case "user.revised": {
        const caption = this.captions.find(
          (c) => c.role === "user" && c.done && c.line === e.line,
        );
        if (caption && e.line !== undefined && e.text) caption.text = e.text;
        break;
      }
      case "reply.started":
        this.caption("assistant", {}, true);
        this.assistantSpeaking = true;
        break;
      case "reply.text":
      case "reply.done":
        this.assistantSpeaking = e.type !== "reply.done";
        this.caption("assistant", e, !this.assistantSpeaking);
        break;
      case "audio.end":
        this.ending = e.id;
        if (!this.player?.playing) this.confirmPlayed();
        break;
      case "yield":
        this.ending = undefined;
        this.player?.stop();
        this.assistantSpeaking = false;
        break;
      case "requests":
        this.requests = e.items ?? [];
        break;
      case "error":
        this.fail(e.message ?? "Voice call error.");
        break;
    }
  }

  private confirmPlayed() {
    if (this.ending === undefined) return;
    this.ws?.send(
      JSON.stringify({ type: "playback.drained", id: this.ending }),
    );
    this.ending = undefined;
  }

  // Shares the speech output path, so iOS keeps it on the loudspeaker too.
  private async playReadyCue() {
    const ctx = this.ctx;
    const buffer = await this.readyCue;
    if (!buffer || !ctx || this.ctx !== ctx || !this.output || !this.readyCue)
      return;
    const cue = ctx.createGain();
    this.cueGain = cue;
    cue.gain.value = 0.5;
    cue.connect(this.output);
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(cue);
    // Prime only the speaker. Capture is already live.
    source.start(ctx.currentTime + 0.1);
  }

  // Both speakers can have an open caption. Finals replace, not append to, partial text.
  private caption(
    role: Caption["role"],
    event: Pick<ServerEvent, "text" | "delta" | "line">,
    done: boolean,
  ) {
    const open = this.captions.find((c) => c.role === role && !c.done);
    const text = (
      event.text || (open?.text ?? "") + (event.delta ?? "")
    ).trimStart();
    if (open) {
      open.text = text;
      open.done = done;
      open.line = event.line;
    } else if (text) {
      this.captions.push({
        id: ++this.nextId,
        role,
        text,
        done,
        line: event.line,
      });
      if (this.captions.length > MAX_CAPTIONS) this.captions.shift();
    }
  }

  private fail(message: string) {
    this.teardown();
    this.error = message;
    this.state = "ended";
  }

  private teardown() {
    document.removeEventListener("visibilitychange", this.onVisible);
    const ws = this.ws;
    this.ws = null;
    this.ending = undefined;
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close();
    for (const t of this.stream?.getTracks() ?? []) t.stop();
    this.stream = null;
    this.capture?.disconnect();
    this.player?.stop();
    this.capture = this.player = null;
    this.output = null;
    this.readyCue = this.cueGain = null;
    if (this.audio) {
      this.audio.srcObject = null;
      this.audio = null;
    }
    this.ctx?.close().catch(() => {});
    this.ctx = null;
    const session = (navigator as AudioSessionNavigator).audioSession;
    if (session) session.type = "auto";
    this.userSpeaking = this.assistantSpeaking = false;
  }
}

export const voice = new Voice();
