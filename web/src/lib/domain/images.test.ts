import { describe, expect, test } from "bun:test";
import type { ImageJob } from "#lib/api/types.ts";
import { elapsed, galleryDays, jobsAhead, presetFor } from "./images.ts";

const job = (
  id: string,
  created: string,
  over: Partial<ImageJob> = {},
): ImageJob => ({
  id,
  type: "generate",
  model: "m",
  prompt: id,
  width: 1024,
  height: 1024,
  count: 1,
  status: "done",
  image_count: 1,
  created_at: created,
  ...over,
});

describe("galleryDays", () => {
  const today = "2026-12-06";
  const jobs = [
    job("old", "2026-12-04T10:00:00"),
    job("a", "2026-12-06T09:00:00", { image_count: 2, count: 2 }),
    job("run", "2026-12-06T10:00:00", {
      status: "generating",
      count: 3,
      image_count: 0,
    }),
    job("bad", "2026-12-06T08:00:00", { status: "error", image_count: 0 }),
  ];

  test("groups newest first by local day", () => {
    const days = galleryDays(jobs, undefined, today);
    expect(days.map((d) => d.title)).toEqual(["Today", "Friday 4 December"]);
    expect(days[0].items.map((i) => i.key)).toEqual([
      "run:p0",
      "run:p1",
      "run:p2",
      "a:0",
      "a:1",
      "bad:e",
    ]);
  });

  test("skips hidden images and empty jobs", () => {
    const days = galleryDays(
      jobs,
      (id, i) => id === "old" || (id === "a" && i === 0),
      today,
    );
    expect(days).toHaveLength(1);
    expect(days[0].items.map((i) => i.key)).toContain("a:1");
    expect(days[0].items.map((i) => i.key)).not.toContain("a:0");
  });
});

test("jobsAhead counts earlier running jobs", () => {
  const a = job("a", "2026-12-06T10:00:00", { status: "generating" });
  const b = job("b", "2026-12-06T10:01:00", { status: "pending" });
  const c = job("c", "2026-12-06T10:02:00", { status: "pending" });
  expect(jobsAhead([a, b, c], c)).toBe(2);
  expect(jobsAhead([a, b, c], a)).toBe(0);
});

test("presetFor and elapsed", () => {
  expect(presetFor(1024, 1024)?.id).toBe("1:1");
  expect(presetFor(1000, 1000)).toBeNull();
  expect(
    elapsed("2026-12-06T10:00:00Z", Date.parse("2026-12-06T10:01:32Z")),
  ).toBe("1:32");
});
