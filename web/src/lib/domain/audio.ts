// Gapless playback of streamed 16-bit mono PCM, shared by message read-aloud
// (a WAV response body) and voice calls (chunks over a WebSocket).

interface PlayerOptions {
  sampleRate?: number;
  /** Plays into this node of a running context instead of its own. */
  output?: AudioNode;
  /** Seconds to wait before playing after a gap, to ride out network jitter. */
  lead?: number;
  /** Seconds of audio to hold at most; a longer queue is dropped to catch up. */
  backlog?: number;
  onIdle?: () => void;
}

export class PcmPlayer {
  private output: AudioNode | null;
  private sampleRate: number;
  private lead: number;
  private backlog: number;
  private onIdle?: () => void;
  private sources = new Set<AudioBufferSourceNode>();
  private scheduledEnd = 0;
  private fresh = true;
  private carry: number | null = null;

  constructor({
    sampleRate = 24000,
    output,
    lead = 0,
    backlog = Number.POSITIVE_INFINITY,
    onIdle,
  }: PlayerOptions = {}) {
    this.sampleRate = sampleRate;
    this.output = output ?? null;
    this.lead = lead;
    this.backlog = backlog;
    this.onIdle = onIdle;
  }

  /** Starts a new utterance: the first chunk fades in to avoid a click. */
  begin(sampleRate = this.sampleRate) {
    this.sampleRate = sampleRate;
    this.scheduledEnd = 0;
    this.fresh = true;
    this.carry = null;
    this.output ??= new AudioContext().destination;
    const ctx = this.output.context as AudioContext;
    if (ctx.state === "suspended") void ctx.resume();
  }

  /** Queues little-endian PCM bytes; odd trailing bytes carry over. */
  push(chunk: Uint8Array) {
    if (!this.output) this.begin();
    const output = this.output as AudioNode;
    const ctx = output.context;
    let bytes = chunk;
    if (this.carry !== null) {
      bytes = new Uint8Array(chunk.length + 1);
      bytes[0] = this.carry;
      bytes.set(chunk, 1);
      this.carry = null;
    }
    if (bytes.length % 2) {
      this.carry = bytes[bytes.length - 1];
      bytes = bytes.subarray(0, bytes.length - 1);
    }
    const n = bytes.length / 2;
    if (n === 0) return;
    const samples = new Float32Array(n);
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    for (let i = 0; i < n; i++) samples[i] = view.getInt16(i * 2, true) / 32768;
    if (this.fresh) {
      const fade = Math.min(Math.floor(this.sampleRate * 0.01), n);
      for (let i = 0; i < fade; i++) samples[i] *= i / fade;
      this.fresh = false;
    }
    const buffer = ctx.createBuffer(1, n, this.sampleRate);
    buffer.getChannelData(0).set(samples);
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.connect(output);
    const now = ctx.currentTime;
    if (this.scheduledEnd - now > this.backlog) this.stop();
    const start = this.scheduledEnd > now ? this.scheduledEnd : now + this.lead;
    source.start(start);
    this.scheduledEnd = start + buffer.duration;
    this.sources.add(source);
    source.onended = () => {
      this.sources.delete(source);
      if (this.sources.size === 0) this.onIdle?.();
    };
  }

  get playing(): boolean {
    return this.sources.size > 0;
  }

  /** Stops what is playing or queued; the player can be reused. */
  stop() {
    for (const s of this.sources) {
      try {
        s.stop();
      } catch {
        // Already stopped.
      }
    }
    this.sources.clear();
    this.scheduledEnd = 0;
  }
}

/** Plays a streamed WAV body; resolves when the stream has been read. */
export async function playWavStream(
  stream: ReadableStream<Uint8Array>,
  player: PcmPlayer,
): Promise<void> {
  const reader = stream.getReader();
  let header = new Uint8Array(0);
  let started = false;
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    if (started) {
      player.push(value);
      continue;
    }
    const merged = new Uint8Array(header.length + value.length);
    merged.set(header);
    merged.set(value, header.length);
    header = merged;
    if (header.length < 44) continue;
    const view = new DataView(header.buffer);
    player.begin(view.getUint32(24, true));
    started = true;
    player.push(header.subarray(44));
  }
}
