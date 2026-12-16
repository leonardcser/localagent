// AmphionLive uses 80 ms microphone frames at 16 kHz and 48 kHz playback.
// Both worklets resample linearly to or from the browser's context rate.

declare const sampleRate: number;
declare function registerProcessor(
  name: string,
  ctor: new () => AudioWorkletProcessor,
): void;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
  process(inputs: Float32Array[][], outputs: Float32Array[][]): boolean;
}

const INPUT = 16000;
const OUTPUT = 48000;
const FRAME = INPUT * 0.08;

class Capture extends AudioWorkletProcessor {
  private step = sampleRate / INPUT;
  private t = 0; // next output position, in input samples after prev
  private prev = 0;
  private frame = new Int16Array(FRAME);
  private n = 0;
  private muted = false;

  constructor() {
    super();
    this.port.onmessage = (e) => {
      this.muted = Boolean(e.data?.muted);
    };
  }

  process(inputs: Float32Array[][]): boolean {
    const input = inputs[0]?.[0];
    if (!input) return true;
    for (let k = 0; k < input.length; k++) {
      const x = this.muted ? 0 : input[k];
      while (this.t <= 1) {
        const v = this.prev + (x - this.prev) * this.t;
        this.frame[this.n++] = Math.max(-1, Math.min(1, v)) * 0x7fff;
        if (this.n === FRAME) {
          this.port.postMessage(this.frame.buffer, [this.frame.buffer]);
          this.frame = new Int16Array(FRAME);
          this.n = 0;
        }
        this.t += this.step;
      }
      this.t -= 1;
      this.prev = x;
    }
    return true;
  }
}

// Playback starts once this much audio is buffered, and the buffer is
// trimmed back to it when the network delivers a backlog.
const PREBUFFER = OUTPUT * 0.1;
// The Talker can deliver a second of speech ahead of real time.
const MAX_BUFFER = OUTPUT * 2;

class Player extends AudioWorkletProcessor {
  private step = OUTPUT / sampleRate;
  private queue: Float32Array[] = [];
  private offset = 0; // read position in queue[0]
  private buffered = 0;
  private playing = false;
  private cur = 0;
  private next = 0;
  private frac = 0;

  constructor() {
    super();
    this.port.onmessage = (e) => {
      if (e.data === "clear") {
        this.queue = [];
        this.cur = this.next = this.frac = 0;
        this.offset = this.buffered = 0;
        this.playing = false;
        return;
      }
      const pcm = new Int16Array(e.data as ArrayBuffer);
      const f = new Float32Array(pcm.length);
      for (let i = 0; i < pcm.length; i++) f[i] = pcm[i] / 0x8000;
      this.queue.push(f);
      this.buffered += f.length;
      if (this.buffered > MAX_BUFFER) this.skip(this.buffered - PREBUFFER);
    };
  }

  private skip(n: number) {
    while (n > 0 && this.queue.length) {
      const left = this.queue[0].length - this.offset;
      const take = Math.min(left, n);
      this.offset += take;
      this.buffered -= take;
      n -= take;
      if (this.offset >= this.queue[0].length) {
        this.queue.shift();
        this.offset = 0;
      }
    }
  }

  private pull(): number {
    if (!this.queue.length) return 0;
    const v = this.queue[0][this.offset++];
    this.buffered--;
    if (this.offset >= this.queue[0].length) {
      this.queue.shift();
      this.offset = 0;
    }
    return v;
  }

  process(_inputs: Float32Array[][], outputs: Float32Array[][]): boolean {
    const out = outputs[0]?.[0];
    if (!out) return true;
    if (!this.playing && this.buffered >= PREBUFFER) this.playing = true;
    if (!this.playing) {
      out.fill(0);
      return true;
    }
    for (let i = 0; i < out.length; i++) {
      out[i] = this.cur + (this.next - this.cur) * this.frac;
      this.frac += this.step;
      while (this.frac >= 1) {
        this.frac -= 1;
        this.cur = this.next;
        this.next = this.pull();
      }
    }
    if (this.buffered <= 0) this.playing = false;
    return true;
  }
}

registerProcessor("voice-capture", Capture);
registerProcessor("voice-player", Player);

export {};
