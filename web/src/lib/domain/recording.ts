// Each backup part needs its own container header. MediaRecorder timeslices
// by themselves are not playable. Stay well under 25 MiB and 30 min per file.
const MAX_BYTES = 12 * 1024 * 1024;
const MAX_MS = 10 * 60 * 1000;

export class Recording {
  private parts: Promise<File>[] = [];
  private recovered: string[] = [];
  private recorder: MediaRecorder;

  constructor(
    stream: MediaStream,
    private ended: () => void,
  ) {
    this.recorder = this.startPart(stream);
  }

  private startPart(stream: MediaStream) {
    const recorder = new MediaRecorder(stream);
    const chunks: Blob[] = [];
    const start = performance.now();
    let size = 0;
    recorder.ondataavailable = ({ data }) => {
      if (data.size) chunks.push(data);
      size += data.size;
      if (
        recorder.state !== "recording" ||
        (size < MAX_BYTES && performance.now() - start < MAX_MS)
      )
        return;
      recorder.stop();
      this.recorder = this.startPart(stream);
    };
    recorder.start(1000);
    this.parts.push(
      new Promise<File>((resolve) => {
        recorder.onstop = () => {
          const type = chunks[0]?.type || recorder.mimeType;
          const ext = type.includes("mp4") ? "m4a" : "webm";
          resolve(new File(chunks, `voice.${ext}`, { type }));
          if (this.recorder === recorder) this.ended();
        };
      }),
    );
    return recorder;
  }

  stop() {
    if (this.recorder.state === "recording") this.recorder.stop();
  }

  /** Resume at the first unconfirmed part; never append a partial result to the draft. */
  async recover(transcribe: (file: File) => Promise<string>) {
    while (this.recovered.length < this.parts.length) {
      const file = await this.parts[this.recovered.length];
      this.recovered.push(file.size ? await transcribe(file) : "");
    }
    return this.recovered.filter(Boolean).join(" ");
  }
}
