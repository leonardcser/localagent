import { describe, expect, test } from "bun:test";
import type { Note, Project, Task } from "#lib/api/types.ts";
import {
  mentionCandidates,
  mentionIndex,
  mentionText,
  segments,
  typedMention,
} from "./mentions.ts";

const A = "aaaaaaaaaaaaaaaa";
const B = "bbbbbbbbbbbbbbbb";
const C = "cccccccccccccccc";

const task = (id: string, extra: Partial<Task> = {}): Task => ({
  id,
  title: id,
  status: "todo",
  priority: "none",
  rank: "a0",
  reminders: [],
  tagIds: [],
  postponed: [],
  focus: [],
  createdAt: 0,
  updatedAt: 0,
  ...extra,
});
const note = (id: string, text: string, updatedAt = 0): Note => ({
  id,
  text,
  createdAt: 0,
  updatedAt,
});
const project = (id: string, extra: Partial<Project> = {}): Project => ({
  id,
  title: id,
  icon: "code",
  status: "active",
  createdAt: 0,
  updatedAt: 0,
  ...extra,
});

describe("segments", () => {
  test("splits text around mentions and keeps other links as text", () => {
    expect(
      segments(`see [Ship](task:${A}) and [site](https://x.dev) [](note:${B})`),
    ).toEqual([
      { text: "see " },
      { label: "Ship", ref: { kind: "task", id: A } },
      { text: " and [site](https://x.dev) " },
      { label: "", ref: { kind: "note", id: B } },
    ]);
  });
});

describe("mentionText", () => {
  test("writes a link whose label cannot break it", () => {
    expect(mentionText({ kind: "project", id: A }, "Fix [bug]\nnow")).toBe(
      `[Fix (bug) now](project:${A})`,
    );
  });
});

describe("typedMention", () => {
  test("finds an @ at a word start up to the caret", () => {
    expect(typedMention("ask @ship it", 9)).toEqual({
      start: 4,
      query: "ship",
    });
    expect(typedMention("@", 1)).toEqual({ start: 0, query: "" });
  });
  test("ignores an @ inside a word, before a space or on an earlier line", () => {
    expect(typedMention("me@mail.com", 11)).toBeNull();
    expect(typedMention("bob @ home", 10)).toBeNull();
    expect(typedMention("@ship\nnext", 10)).toBeNull();
  });
});

describe("mentionCandidates", () => {
  const items = {
    tasks: [
      task(A, { title: "Write docs", updatedAt: 2 }),
      task(C, { title: "Docs site", status: "done", updatedAt: 3 }),
    ],
    notes: [note(B, "Docs idea\nmore", 1)],
    projects: [project("p1", { title: "Docs" })],
  };
  test("ranks title starts, then projects, open tasks, notes, closed tasks", () => {
    expect(mentionCandidates("docs", items).map((c) => c.title)).toEqual([
      "Docs",
      "Docs idea",
      "Docs site",
      "Write docs",
    ]);
  });
  test("leaves out the item being written", () => {
    expect(
      mentionCandidates("", items, { kind: "task", id: A }).map(
        (c) => c.ref.id,
      ),
    ).toEqual(["p1", B, C]);
  });
});

describe("mentionIndex", () => {
  test("lists who mentions each item, except itself", () => {
    const index = mentionIndex({
      tasks: [task(A, { notes: `[n](note:${B}) [me](task:${A})` })],
      notes: [note(B, `[t](task:${A}) [t](task:${A})`)],
      projects: [project(C, { description: `[t](task:${A})` })],
    });
    expect(index.get(`task:${A}`)).toEqual([
      { kind: "project", id: C },
      { kind: "note", id: B },
    ]);
    expect(index.get(`note:${B}`)).toEqual([{ kind: "task", id: A }]);
  });
});
