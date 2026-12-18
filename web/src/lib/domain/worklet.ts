// Calls and dictation take 80 ms microphone frames at 16 kHz, resampled linearly
// from the browser's context rate.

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
      if (e.data === "finish") {
        // The final syllable may occupy only part of a frame.
        if (this.n) this.port.postMessage(this.frame.slice(0, this.n).buffer);
        this.n = 0;
        this.muted = true;
        this.port.postMessage("finished");
      } else {
        this.muted = Boolean(e.data?.muted);
      }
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

registerProcessor("voice-capture", Capture);

export {};
