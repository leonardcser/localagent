import { expect, test } from "bun:test";
import { PcmPlayer } from "./audio";

test("a burst of voice packets plays in order until interrupted", () => {
  const starts: number[] = [];
  let stopped = 0;
  const context = {
    currentTime: 0,
    createBuffer: (_: number, length: number, rate: number) => ({
      duration: length / rate,
      getChannelData: () => new Float32Array(length),
    }),
    createBufferSource: () => ({
      connect() {},
      start: (at: number) => starts.push(at),
      stop: () => stopped++,
    }),
  };
  const player = new PcmPlayer({
    output: { context } as unknown as AudioNode,
    sampleRate: 48000,
    lead: 0.1,
  });
  const packet = new Uint8Array(7680 * 2); // 160 ms at 48 kHz
  for (let i = 0; i < 20; i++) player.push(packet);
  expect(stopped).toBe(0);
  expect(starts[19]).toBeCloseTo(0.1 + 19 * 0.16);
  player.stop();
  expect(stopped).toBe(20);
  context.currentTime = 1;
  player.push(packet);
  expect(starts[20]).toBeCloseTo(1.1);
});
