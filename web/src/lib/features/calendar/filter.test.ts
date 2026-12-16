import { expect, test } from "bun:test";
import type { Entry } from "#lib/api/types.ts";
import { parseFilter, shows } from "./filter.ts";
import type { EntryItem } from "./items.ts";

const block = (patch: Partial<Entry>, done = false): EntryItem => {
  const entry: Entry = {
    id: "e",
    calendarId: "c",
    status: "confirmed",
    busy: true,
    reminders: [],
    tagIds: [],
    createdAt: 0,
    updatedAt: 0,
    ...patch,
  };
  return {
    kind: "entry",
    id: "e",
    entry,
    occurrence: { entryId: "e", start: 0, end: 1, title: "x" },
    title: "x",
    start: 0,
    end: 1,
    allDay: false,
    done,
    editable: true,
  };
};

test("the calendar leaves habit blocks out until asked, and a block goes with its task", () => {
  const usual = parseFilter(null);
  expect(shows(block({}), usual)).toBe(true);
  expect(shows(block({ habitId: "h" }), usual)).toBe(false);
  expect(shows(block({ habitId: "h" }), { ...usual, habits: true })).toBe(true);
  // Its task was filtered out, so the block has none.
  expect(shows(block({ taskId: "t" }), usual)).toBe(false);
  expect(shows(block({}, true), { ...usual, done: false })).toBe(false);
  expect(parseFilter('{"habits":true,"area":"a"}')).toMatchObject({
    habits: true,
    events: true,
    area: "a",
  });
});
