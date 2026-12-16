import { transcribe } from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import { chat } from "./chat.svelte.ts";

/** Push-to-talk dictation into the composer: record, transcribe, insert. */
class Dictation {
  state = $state<"idle" | "recording" | "transcribing">("idle");
  stream = $state<MediaStream | null>(null);
  private recorder: MediaRecorder | null = null;
  private sendWhenDone = false;

  async start() {
    if (this.state !== "idle") return;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const chunks: Blob[] = [];
      const recorder = new MediaRecorder(stream);
      recorder.ondataavailable = (e) => {
        if (e.data.size > 0) chunks.push(e.data);
      };
      recorder.onstop = () => {
        for (const t of stream.getTracks()) t.stop();
        this.stream = null;
        void this.finish(new Blob(chunks, { type: recorder.mimeType }));
      };
      recorder.start();
      this.recorder = recorder;
      this.stream = stream;
      this.state = "recording";
    } catch (err) {
      reportError(err, "Microphone unavailable");
    }
  }

  /** Stops recording; with `send`, sends the message once transcribed. */
  stop(send = false) {
    if (this.state !== "recording") return;
    this.sendWhenDone = send;
    this.state = "transcribing";
    this.recorder?.stop();
    this.recorder = null;
  }

  private async finish(blob: Blob) {
    const ext = blob.type.includes("mp4") ? "m4a" : "webm";
    try {
      const text = await transcribe(
        new File([blob], `voice.${ext}`, { type: blob.type }),
      );
      if (text)
        chat.draft = chat.draft.trim() ? `${chat.draft.trim()} ${text}` : text;
      if (this.sendWhenDone) await chat.send();
    } catch (err) {
      reportError(err, "Couldn't transcribe");
    } finally {
      this.state = "idle";
      this.sendWhenDone = false;
    }
  }
}

export const dictation = new Dictation();
