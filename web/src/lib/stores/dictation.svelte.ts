import { transcribe } from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import { LiveDictation } from "#lib/api/dictation.ts";
import { Recording } from "#lib/domain/recording.ts";
import { chat } from "./chat.svelte.ts";

/** Live text stays out of the draft until the complete recording is accounted for. */
class Dictation {
  state = $state<"idle" | "starting" | "recording" | "transcribing" | "failed">(
    "idle",
  );
  frame = $state.raw<ArrayBuffer | null>(null);
  text = $state("");
  preview = $state("");
  local = $state(false);
  private backup: Recording | null = null;
  private sendWhenDone = false;

  async start() {
    if (this.state !== "idle") return;
    this.state = "starting";
    const live = new LiveDictation(
      (text, preview) => {
        this.text = text;
        this.preview = preview;
      },
      () => {
        this.local = true;
        this.text = this.preview = "";
      },
    );
    let mic: MediaStream | undefined;
    try {
      const [stream] = await Promise.all([
        navigator.mediaDevices.getUserMedia({ audio: true }),
        live.prepare(),
      ]);
      mic = stream;
      this.backup = new Recording(stream, async () => {
        this.state = "transcribing";
        const result = live.finish();
        for (const t of stream.getTracks()) t.stop();
        const text = await result;
        if (text === null) await this.recover();
        else await this.insert(text);
      });
      this.state = "recording";
      live.start(stream, (frame) => {
        this.frame = frame;
      });
    } catch (err) {
      live.close();
      for (const t of mic?.getTracks() ?? []) t.stop();
      this.reset();
      reportError(err, "Microphone unavailable");
    }
  }

  /** Stops recording; with `send`, sends the message once transcribed. */
  stop(send = false) {
    if (this.state !== "recording") return;
    this.sendWhenDone = send;
    this.state = "transcribing";
    this.backup?.stop();
  }

  retry() {
    if (this.state === "failed") void this.recover();
  }

  private async recover() {
    if (!this.backup) return;
    this.state = "transcribing";
    try {
      await this.insert(await this.backup.recover(transcribe));
    } catch {
      this.sendWhenDone = false;
      this.state = "failed";
    }
  }

  private async insert(text: string) {
    const send = this.sendWhenDone;
    this.reset();
    if (!text) return;
    chat.draft = chat.draft.trim() ? `${chat.draft.trim()} ${text}` : text;
    if (send) await chat.send();
  }

  reset() {
    this.state = "idle";
    this.backup = null;
    this.frame = null;
    this.sendWhenDone = this.local = false;
    this.text = this.preview = "";
  }
}

export const dictation = new Dictation();
