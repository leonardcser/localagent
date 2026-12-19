import { speech } from "#lib/api/chat.ts";
import { reportError } from "#lib/api/client.ts";
import { PcmPlayer, playWavStream } from "#lib/domain/audio.ts";

/** Reads one message aloud at a time. */
class ReadAloud {
  current = $state<string | null>(null);
  private abort: AbortController | null = null;
  private player = new PcmPlayer({
    onIdle: () => {
      if (!this.abort) this.current = null;
    },
  });

  stop() {
    this.abort?.abort();
    this.abort = null;
    this.player.stop();
    this.current = null;
  }

  async toggle(key: string, text: string) {
    const same = this.current === key;
    this.stop();
    if (same) return;
    this.current = key;
    const abort = new AbortController();
    this.abort = abort;
    try {
      const stream = await speech(text, abort.signal);
      if (stream) await playWavStream(stream, this.player);
    } catch (err) {
      if (!abort.signal.aborted) {
        reportError(err, "Couldn't read the message");
        this.current = null;
      }
    } finally {
      if (this.abort === abort) this.abort = null;
      if (!this.player.playing && this.current === key) this.current = null;
    }
  }
}

export const readAloud = new ReadAloud();
