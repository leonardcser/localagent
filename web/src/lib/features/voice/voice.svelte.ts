// Voice calls: full-duplex conversation with the duplex engine through
// localagent (/api/voice). The microphone streams 24 kHz PCM up, the
// engine's voice streams back, and JSON events carry captions, speaking
// state and background agent activity.

import workletUrl from "./worklet.ts?worker&url";

/** `starting`: the voice engine is loading its model (a cold start). */
export type CallState = "idle" | "connecting" | "starting" | "live" | "ended";

export interface Caption {
  id: number;
  role: "user" | "assistant";
  text: string;
  /** Spoken from a background agent result. */
  inject: boolean;
  done: boolean;
}

interface ServerEvent {
  type: "starting" | "ready" | "caption" | "speaking" | "agent" | "error";
  role?: "user" | "assistant";
  text?: string;
  inject?: boolean;
  speaking?: boolean;
  working?: boolean;
  code?: string;
  message?: string;
}

const MAX_CAPTIONS = 8;

// Safari's Audio Session API: "play-and-record" keeps output on the
// loudspeaker while the microphone is open.
type AudioSessionNavigator = Navigator & { audioSession?: { type: string } };

class Voice {
  state = $state<CallState>("idle");
  error = $state("");
  muted = $state(false);
  userSpeaking = $state(false);
  assistantSpeaking = $state(false);
  agentWorking = $state(false);
  captions = $state<Caption[]>([]);

  private ctx: AudioContext | null = null;
  private stream: MediaStream | null = null;
  private capture: AudioWorkletNode | null = null;
  private player: AudioWorkletNode | null = null;
  private audio: HTMLAudioElement | null = null;
  private ws: WebSocket | null = null;
  private nextId = 0;

  get active() {
    return this.state !== "idle";
  }

  /** Starts a call. Call it from a user gesture: iOS only unlocks audio there. */
  async start() {
    if (this.state !== "idle") return;
    this.state = "connecting";
    this.error = "";
    this.captions = [];
    this.muted =
      this.userSpeaking =
      this.assistantSpeaking =
      this.agentWorking =
        false;

    // Created synchronously inside the gesture, before any await.
    const ctx = new AudioContext({ latencyHint: "interactive" });
    this.ctx = ctx;
    const unlocked = ctx.resume();
    const session = (navigator as AudioSessionNavigator).audioSession;
    if (session) session.type = "play-and-record";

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
        ctx.audioWorklet.addModule(workletUrl),
        unlocked,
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
    this.capture?.port.postMessage({ muted: this.muted });
  }

  private setupAudio(ctx: AudioContext, stream: MediaStream) {
    const capture = new AudioWorkletNode(ctx, "voice-capture", {
      numberOfOutputs: 0,
    });
    capture.port.onmessage = (e: MessageEvent<ArrayBuffer>) => {
      if (this.state === "live" && this.ws?.readyState === WebSocket.OPEN) {
        this.ws.send(e.data);
      }
    };
    ctx.createMediaStreamSource(stream).connect(capture);
    this.capture = capture;

    // Playback goes through an inline <audio> element: on iOS this keeps
    // it on the loudspeaker instead of the earpiece while recording.
    const player = new AudioWorkletNode(ctx, "voice-player", {
      numberOfInputs: 0,
      outputChannelCount: [1],
    });
    const out = ctx.createMediaStreamDestination();
    player.connect(out);
    const audio = new Audio();
    audio.setAttribute("playsinline", "");
    audio.autoplay = true;
    audio.srcObject = out.stream;
    audio.play().catch(() => {});
    this.player = player;
    this.audio = audio;

    for (const track of stream.getAudioTracks()) {
      track.onended = () => this.fail("The microphone was disconnected.");
    }
    // Interruptions (calls, Siri) and backgrounding suspend the context;
    // resume as soon as the page is usable again. The server keeps the
    // engine fed with silence meanwhile.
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
      if (e.data instanceof ArrayBuffer) {
        this.player?.port.postMessage(e.data, [e.data]);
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
      case "ready":
        this.state = "live";
        break;
      case "caption":
        if (e.role && e.text) this.caption(e.role, e.text, Boolean(e.inject));
        break;
      case "speaking":
        if (e.role === "user") this.userSpeaking = Boolean(e.speaking);
        if (e.role === "assistant") {
          this.assistantSpeaking = Boolean(e.speaking);
          if (!e.speaking) this.endCaption("assistant");
        }
        break;
      case "agent":
        this.agentWorking = Boolean(e.working);
        break;
      case "error":
        this.fail(e.message ?? "Voice call error.");
        break;
    }
  }

  /**
   * Assistant captions arrive as token deltas, user captions whole once
   * transcribed. A user caption lands after the assistant may already have
   * started answering, so it goes before that open assistant caption.
   */
  private caption(role: Caption["role"], text: string, inject: boolean) {
    const last = this.captions.at(-1);
    const open = last?.role === "assistant" && !last.done ? last : undefined;
    if (role === "assistant" && open?.inject === inject) {
      open.text += text;
      return;
    }
    if (role === "assistant" && open) open.done = true;
    const caption = {
      id: ++this.nextId,
      role,
      text: text.trimStart(),
      inject,
      done: role === "user",
    };
    if (role === "user" && open) this.captions.splice(-1, 0, caption);
    else this.captions.push(caption);
    if (this.captions.length > MAX_CAPTIONS) this.captions.shift();
  }

  private endCaption(role: Caption["role"]) {
    const last = this.captions.at(-1);
    if (last?.role === role) last.done = true;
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
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close();
    for (const t of this.stream?.getTracks() ?? []) t.stop();
    this.stream = null;
    this.capture?.disconnect();
    this.player?.disconnect();
    this.capture = this.player = null;
    if (this.audio) {
      this.audio.srcObject = null;
      this.audio = null;
    }
    this.ctx?.close().catch(() => {});
    this.ctx = null;
    const session = (navigator as AudioSessionNavigator).audioSession;
    if (session) session.type = "auto";
    this.userSpeaking = this.assistantSpeaking = this.agentWorking = false;
  }
}

export const voice = new Voice();
