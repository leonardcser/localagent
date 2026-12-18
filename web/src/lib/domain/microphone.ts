import workletUrl from "./worklet.ts?worker&url";

/** Resume inside the tap handler so iOS unlocks the context. */
export async function prepareCapture(ctx: AudioContext) {
  await Promise.all([ctx.resume(), ctx.audioWorklet.addModule(workletUrl)]);
}

/** Calls and dictation share 80 ms frames of 16 kHz mono PCM16. */
export function captureMicrophone(
  ctx: AudioContext,
  stream: MediaStream,
  frame: (pcm: ArrayBuffer) => void,
  failed: () => void,
) {
  const source = ctx.createMediaStreamSource(stream);
  const node = new AudioWorkletNode(ctx, "voice-capture", {
    numberOfOutputs: 0,
  });
  let flushed: (() => void) | undefined;
  node.onprocessorerror = failed;
  node.port.onmessage = ({ data }) => {
    if (data === "finished") flushed?.();
    else frame(data);
  };
  source.connect(node);
  return {
    mute: (muted: boolean) => node.port.postMessage({ muted }),
    finish(done: () => void) {
      flushed = done;
      node.port.postMessage("finish");
    },
    disconnect() {
      node.onprocessorerror = null;
      node.port.close();
      source.disconnect();
      node.disconnect();
    },
  };
}
