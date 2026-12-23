import { captureMicrophone, prepareCapture } from "#lib/domain/microphone.ts";

const BYTES_PER_SECOND = 32000;

/** One microphone stream. Only an acknowledged finish may replace the local recording. */
export class LiveDictation {
  private context: AudioContext | null = null;
  private capture: ReturnType<typeof captureMicrophone> | null = null;
  private started = 0;
  private socket: WebSocket | null = null;
  private pending: ArrayBuffer[] = [];
  private bytes = 0;
  private flushed = false;
  private closed = false;
  private timer?: ReturnType<typeof setTimeout>;
  private committed = "";
  private resolve!: (text: string | null) => void;
  private result = new Promise<string | null>((resolve) => {
    this.resolve = resolve;
  });

  constructor(
    private update: (text: string) => void,
    private fallback: () => void,
  ) {}

  // Unlock audio synchronously in the tap handler on iOS. An unsupported
  // worklet must not prevent the independent MediaRecorder from starting.
  async prepare() {
    try {
      const ctx = new AudioContext();
      this.context = ctx;
      const deadline = new Promise<void>((resolve) => {
        this.timer = setTimeout(() => {
          this.close();
          resolve();
        }, 2000);
      });
      await Promise.race([deadline, prepareCapture(ctx)]);
      clearTimeout(this.timer);
    } catch {
      this.close();
    }
  }

  start(stream: MediaStream, meter: (pcm: ArrayBuffer) => void) {
    const ctx = this.context;
    if (!ctx) return;
    try {
      const ws = new WebSocket(
        `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}/api/transcribe`,
      );
      this.socket = ws;
      this.timer = setTimeout(() => this.close(), 4000);
      ws.onopen = () => {
        clearTimeout(this.timer);
        for (const frame of this.pending) ws.send(frame);
        this.pending = [];
      };
      ws.onerror = ws.onclose = () => this.close();
      ws.onmessage = (e) => {
        try {
          const msg = JSON.parse(e.data);
          if (msg.type === "done" && this.flushed && msg.bytes === this.bytes) {
            this.close(this.committed);
          } else if (msg.type === "commit" && typeof msg.text === "string") {
            // Speech after a split is still on screen; the next preview covers it.
            this.committed = `${this.committed} ${msg.text}`.trim();
          } else if (msg.type === "preview" && typeof msg.text === "string") {
            this.update(`${this.committed} ${msg.text}`.trim());
          } else this.close();
        } catch {
          this.close();
        }
      };
      this.started = ctx.currentTime;
      ctx.onstatechange = () => {
        if (ctx.state !== "running") this.close();
      };
      this.capture = captureMicrophone(
        ctx,
        stream,
        (data) => {
          meter(data);
          this.bytes += data.byteLength;
          if (ws.readyState === WebSocket.CONNECTING) this.pending.push(data);
          else if (
            ws.readyState === WebSocket.OPEN &&
            ws.bufferedAmount < BYTES_PER_SECOND * 3
          )
            ws.send(data);
          else this.close();
        },
        () => this.close(),
      );
    } catch {
      this.close();
    }
  }

  finish() {
    const ctx = this.context;
    if (!this.capture || !ctx || this.socket?.readyState !== WebSocket.OPEN)
      this.close();
    else {
      this.timer = setTimeout(() => this.close(), 500);
      this.capture.finish(() => {
        // Compare against the audio clock, not JS scheduling delays.
        const duration = ctx.currentTime - this.started;
        if (
          this.socket?.readyState !== WebSocket.OPEN ||
          !this.bytes ||
          this.bytes / BYTES_PER_SECOND < duration - 0.35
        ) {
          this.close();
          return;
        }
        this.flushed = true;
        clearTimeout(this.timer);
        this.timer = setTimeout(() => this.close(), 15000);
        this.releaseAudio();
        this.socket.send("finish");
      });
    }
    return this.result;
  }

  private releaseAudio() {
    if (this.capture) {
      this.capture.disconnect();
      this.capture = null;
    }
    if (this.context) {
      this.context.onstatechange = null;
      void this.context.close();
      this.context = null;
    }
  }

  close(text: string | null = null) {
    if (this.closed) return;
    this.closed = true;
    clearTimeout(this.timer);
    this.releaseAudio();
    if (this.socket) {
      this.socket.onopen =
        this.socket.onmessage =
        this.socket.onerror =
        this.socket.onclose =
          null;
      this.socket.close();
      this.socket = null;
    }
    this.pending = [];
    if (text === null) this.fallback();
    this.resolve(text);
  }
}
