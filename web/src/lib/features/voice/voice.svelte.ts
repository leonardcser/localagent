import type { MicVAD } from "@ricky0123/vad-web";
import { base64ToBytes, PcmPlayer } from "#lib/domain/audio.ts";

// Cascaded voice mode: VAD in the browser, speech-to-text, the agent and
// text-to-speech on the gateway, over the /api/voice WebSocket. Self-contained:
// the rest of the app only calls `voice.start()` and renders <VoiceOverlay />
// while `voice.active`.

export type VoiceState =
  | "idle"
  | "connecting"
  | "listening"
  | "processing"
  | "speaking";

interface VoiceMessage {
  type: string;
  data?: string;
  text?: string;
  content?: string;
  state?: string;
  message?: string;
}

/** Must match the installed onnxruntime-web version. */
const ORT_WASM = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.31.1/dist/";

class Voice {
  state = $state<VoiceState>("idle");
  transcript = $state("");
  response = $state("");
  error = $state("");

  get active() {
    return this.state !== "idle";
  }

  private ws: WebSocket | null = null;
  private vad: MicVAD | null = null;
  private player = new PcmPlayer();

  async start() {
    if (this.state !== "idle") return;
    this.state = "connecting";
    this.error = "";
    this.transcript = "";
    this.response = "";
    try {
      const proto = location.protocol === "https:" ? "wss:" : "ws:";
      const ws = new WebSocket(`${proto}//${location.host}/api/voice`);
      this.ws = ws;
      await new Promise<void>((resolve, reject) => {
        ws.onopen = () => resolve();
        ws.onerror = () => reject(new Error("Couldn't connect to voice mode"));
        setTimeout(() => reject(new Error("Voice mode timed out")), 10_000);
      });
      ws.onmessage = (e) => this.handle(JSON.parse(e.data));
      ws.onclose = () => {
        if (this.state !== "idle") this.stop();
      };

      const { MicVAD } = await import("@ricky0123/vad-web");
      this.vad = await MicVAD.new({
        model: "v5",
        baseAssetPath: "/vad/",
        onnxWASMBasePath: ORT_WASM,
        onSpeechStart: () => {
          if (this.state === "speaking" || this.state === "processing") {
            this.player.stop();
            this.send({ type: "interrupt" });
          }
        },
        onSpeechEnd: (audio: Float32Array) => {
          const bytes = new Uint8Array(audio.buffer);
          let binary = "";
          for (let i = 0; i < bytes.length; i++)
            binary += String.fromCharCode(bytes[i]);
          this.send({ type: "audio", data: btoa(binary) });
        },
      });
      await this.vad.start();
      this.state = "listening";
    } catch (err) {
      this.cleanup();
      this.state = "idle";
      this.error =
        err instanceof Error ? err.message : "Voice mode failed to start";
    }
  }

  stop() {
    this.state = "idle";
    this.transcript = "";
    this.response = "";
    this.cleanup();
  }

  private cleanup() {
    this.player.close();
    this.vad?.destroy();
    this.vad = null;
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.close();
    this.ws = null;
  }

  private send(msg: VoiceMessage) {
    if (this.ws?.readyState === WebSocket.OPEN)
      this.ws.send(JSON.stringify(msg));
  }

  private handle(msg: VoiceMessage) {
    switch (msg.type) {
      case "status":
        if (
          msg.state === "listening" ||
          msg.state === "processing" ||
          msg.state === "speaking"
        )
          this.state = msg.state;
        if (msg.state === "listening") {
          this.transcript = "";
          this.response = "";
        }
        break;
      case "stt":
        this.transcript = msg.text ?? "";
        break;
      case "text":
        this.response = msg.content ?? "";
        break;
      case "audio_start":
        this.player.begin(Number.parseInt(msg.data ?? "24000", 10));
        break;
      case "audio":
        if (msg.data) this.player.push(base64ToBytes(msg.data));
        break;
      case "error":
        this.error = msg.message ?? "Voice mode error";
        break;
    }
  }
}

export const voice = new Voice();
