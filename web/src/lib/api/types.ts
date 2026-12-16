// Wire types of the gateway JSON API. Moments are UTC milliseconds and days
// are "YYYY-MM-DD".

export type Priority = "none" | "low" | "medium" | "high";
export type TaskStatus = "todo" | "doing" | "done" | "cancelled";
/** A repeating task's next date follows the schedule, or counts from when it was done. */
export type RepeatFrom = "due" | "done";

/** The calendar event a task's deadline is tied to, as the task carries it. */
export interface DeadlineEvent {
  title: string;
  startOn?: string;
  startAt?: number;
}

export interface Task {
  id: string;
  parentId?: string;
  /** Fractional index among its siblings. */
  rank: string;
  title: string;
  notes?: string;
  /** A link the task is about; "read later" tasks carry one. */
  url?: string;
  status: TaskStatus;
  /** How far along a task in progress is, from 0 to 100. */
  progress?: number;
  priority: Priority;
  /** When the task is planned: a day ("2026-03-04") or a moment (ms). */
  dueOn?: string;
  dueAt?: number;
  /** When it must be done by, for real deadlines only: a day, a moment or the start of an event. */
  deadlineOn?: string;
  deadlineAt?: number;
  eventId?: string;
  event?: DeadlineEvent;
  estimateMinutes?: number;
  /** RFC 5545 rule without the "RRULE:" prefix, e.g. "FREQ=WEEKLY;BYDAY=MO". */
  rrule?: string;
  repeatFrom?: RepeatFrom;
  /** Minutes before the planned moment. */
  reminders: number[];
  tagIds: string[];
  /** Days it was planned for and pushed back from, oldest first. */
  postponed: string[];
  /** The goal it works toward; a subtask without one works toward its parent's. */
  goalId?: string;
  /** The project it belongs to; a subtask without one belongs to its parent's. */
  projectId?: string;
  /** Days it is one of the day's few focus tasks, oldest first. */
  focus: string[];
  createdAt: number;
  updatedAt: number;
  /** When it was done or cancelled. */
  closedAt?: number;
}

type Patch<T, K extends keyof T> = { [P in K]?: T[P] | null } & { id?: string };

/** Fields to change; `null` clears a field on the server. */
export type TaskPatch = Patch<
  Task,
  | "parentId"
  | "rank"
  | "title"
  | "notes"
  | "url"
  | "status"
  | "progress"
  | "priority"
  | "dueOn"
  | "dueAt"
  | "deadlineOn"
  | "deadlineAt"
  | "eventId"
  | "estimateMinutes"
  | "rrule"
  | "repeatFrom"
  | "reminders"
  | "tagIds"
  | "goalId"
  | "projectId"
  | "focus"
>;

/** A tag; top-level tags are areas and color what they tag. */
export interface Tag {
  id: string;
  parentId?: string;
  name: string;
  hue?: number;
  /** Fractional index among its siblings. */
  rank: string;
  /** "Parent::Child". */
  path: string;
  createdAt: number;
  updatedAt: number;
}

export type TagPatch = Patch<Tag, "parentId" | "name" | "hue" | "rank">;

/** Local calendars are edited in the app; caldav and ics ones are read-only copies. */
export type CalendarSource = "local" | "caldav" | "ics";

export interface Calendar {
  id: string;
  rank: string;
  name: string;
  hue?: number;
  source: CalendarSource;
  accountId?: string;
  url?: string;
  visible: boolean;
  syncedAt?: number;
  syncError?: string;
  createdAt: number;
  updatedAt: number;
}

export type CalendarPatch = Patch<
  Calendar,
  "name" | "hue" | "rank" | "visible"
> & {
  /** Set on creation only, with `accountId` and `url`. */
  source?: CalendarSource;
  accountId?: string;
  url?: string;
};

/** A CalDAV account, such as iCloud with an app-specific password. */
export interface Account {
  id: string;
  server: string;
  username: string;
  createdAt: number;
  updatedAt: number;
}

/** A calendar an account offers, to subscribe to. */
export interface RemoteCalendar {
  url: string;
  name: string;
  hue?: number;
}

export type EntryStatus = "confirmed" | "tentative" | "cancelled";

/** One occurrence of a series moved, changed or cancelled. */
export interface Override {
  /** The original start in iCalendar form: "20260304" or "20260304T080000Z". */
  recurrenceId: string;
  cancelled?: boolean;
  startOn?: string;
  endOn?: string;
  startAt?: number;
  endAt?: number;
  title?: string;
  notes?: string;
  location?: string;
}

/**
 * An event (with its own title) or a time block reserved for a task, habit or
 * project. All-day entries use days with an exclusive end; timed ones use
 * moments.
 */
export interface Entry {
  id: string;
  calendarId: string;
  taskId?: string;
  habitId?: string;
  projectId?: string;
  title?: string;
  notes?: string;
  location?: string;
  startOn?: string;
  endOn?: string;
  startAt?: number;
  endAt?: number;
  /** IANA zone a timed series repeats in. */
  tz?: string;
  rrule?: string;
  status: EntryStatus;
  /** False: shows as free time. */
  busy: boolean;
  /** Minutes before each occurrence. */
  reminders: number[];
  tagIds: string[];
  /** Set on entries copied from a remote calendar. */
  uid?: string;
  overrides?: Override[];
  createdAt: number;
  updatedAt: number;
}

export type EntryPatch = Patch<
  Entry,
  | "calendarId"
  | "taskId"
  | "habitId"
  | "projectId"
  | "title"
  | "notes"
  | "location"
  | "startOn"
  | "endOn"
  | "startAt"
  | "endAt"
  | "tz"
  | "rrule"
  | "status"
  | "busy"
  | "reminders"
  | "tagIds"
>;

/** An occurrence as the calendar draws it; all-day ones span local midnights. */
export interface Occurrence {
  entryId: string;
  /** Set for occurrences of a series; names the one to change. */
  recurrenceId?: string;
  start: number;
  end: number;
  startOn?: string;
  endOn?: string;
  title: string;
  notes?: string;
  location?: string;
}

/** Local "HH:MM" times of the evening nudges; "" turns one off. */
export interface Evening {
  atStake: string;
  review: string;
}

/** A day's record. A habit done at several times of day sets one `checked`
 * bit per time done and counts them in `amount`. A `missed` bit marks a time
 * let go for the day: a miss decided early, no longer open. */
export interface HabitDay {
  amount: number;
  goal: number;
  checked?: number;
  missed?: number;
}

/** A place in the daily routine; `rank` sorts it among all habits' slots. */
export interface HabitSlot {
  label?: string;
  rank: string;
  /** Done together with the other slots of this stack, one after the other. */
  stack?: string;
}

export interface Habit {
  id: string;
  title: string;
  negative: boolean;
  /** A habit to quit: any slip ends the streak. */
  quit: boolean;
  startOn: string;
  /** Archived from this day on. */
  endOn?: string;
  /** Days a week it is done, any days; `weekdays` are then the planned ones. */
  weeklyGoal: number;
  weekdays: number;
  /** Due this many days after it was last done, and until it is done again. */
  every: number;
  icon: string;
  hue?: number;
  amountGoal: number;
  amountStep: number;
  unit?: string;
  /** One per time of day the habit is done, each with its own routine place. */
  slots: HabitSlot[];
  /** Rated 1 to `ratingScale` each day; `amountGoal` is the bar for a good day. */
  rating: boolean;
  /** A count goal shows as a ring of segments rather than a counter. */
  segmented: boolean;
  /** The goal it supports. */
  goalId?: string;
  days: Record<string, HabitDay>;
  createdAt: number;
  updatedAt: number;
}

/** Excused days: nothing counts and no streak breaks. Without `habitId` it
 * covers every habit; without `endOn` it lasts until resumed. */
export interface DayOff {
  id: string;
  habitId?: string;
  startOn: string;
  /** The day habits resume (exclusive). */
  endOn?: string;
  note?: string;
  createdAt: number;
  updatedAt: number;
}

/** A saved link of the link library. */
export interface Link {
  id: string;
  /** The project it is for (its repository, its website). */
  projectId?: string;
  url: string;
  title?: string;
  notes?: string;
  tagIds: string[];
  createdAt: number;
  updatedAt: number;
}

export type LinkPatch = Patch<
  Link,
  "projectId" | "url" | "title" | "notes" | "tagIds"
>;

export type ImageJobType = "generate" | "edit" | "upscale";

/** An image job of the Images page; results are fetched by index. */
export interface ImageJob {
  id: string;
  type: ImageJobType;
  model: string;
  prompt: string;
  negative_prompt?: string;
  width: number;
  height: number;
  seed?: number;
  steps?: number;
  guidance_scale?: number;
  scale?: number;
  count: number;
  source_images?: number;
  status: "pending" | "generating" | "done" | "error";
  image_count: number;
  error?: string;
  created_at: string;
}

export interface ImageModels {
  generate: string[];
  edit: string[];
  upscale: string[];
  loaded_model: string | null;
}

export interface ActivityEvent {
  event_type: string;
  timestamp: string;
  message: string;
  detail?: Record<string, unknown>;
}

/**
 * Where a chat message came from: typed by the user, said in a voice call,
 * the agent's reply, or proactive (reminder, heartbeat, cron, system).
 */
export type MessageSource =
  | "user"
  | "voice"
  | "reply"
  | "reminder"
  | "heartbeat"
  | "cron"
  | "system"
  /** A turn the user stopped after it acted; carries its activity. */
  | "stopped";

/** A message of the chat timeline, as history and live events carry it. */
export interface ChatMessage {
  /** Stable and increasing with time; the paging cursor. */
  id: number;
  ts: string;
  role: "user" | "assistant";
  source: MessageSource;
  content?: string;
  /** Upload names, see mediaUrl. */
  media?: string[];
  dismissed: boolean;
  /** The tool trace of the turn that produced a reply. */
  activity?: ActivityEvent[];
}

/** One page of history, oldest first; `has_more` when older pages exist. */
export interface HistoryPage {
  messages: ChatMessage[];
  has_more: boolean;
}

/** How long a goal runs; only for grouping, its dates are the period. */
export type Horizon = "week" | "month" | "quarter" | "year" | "custom";
/** Done or not, a number toward `target`, or linked tasks done. */
export type Measure = "done" | "number" | "tasks";
export type GoalStatus = "active" | "achieved" | "dropped";

/** What the user works toward over a period, and why. */
export interface Goal {
  id: string;
  /** The bigger goal it supports. */
  parentId?: string;
  title: string;
  icon: string;
  /** Its color; without one it takes its icon's. */
  hue?: number;
  horizon: Horizon;
  startOn: string;
  /** The day after the last. */
  endOn: string;
  why?: string;
  doneWhen?: string;
  measure: Measure;
  target?: number;
  unit?: string;
  /** Ambitious on purpose: 70% of it is a win. */
  stretch: boolean;
  /** What could get in the way, and what the user will do then. */
  obstacle?: string;
  plan?: string;
  /** The area it belongs to. */
  tagId?: string;
  status: GoalStatus;
  rank: string;
  /** Progress logged toward a number goal, by day. */
  days: Record<string, number>;
  createdAt: number;
  updatedAt: number;
  closedAt?: number;
}

export type GoalPatch = Patch<
  Goal,
  | "parentId"
  | "title"
  | "icon"
  | "hue"
  | "horizon"
  | "startOn"
  | "endOn"
  | "why"
  | "doneWhen"
  | "measure"
  | "target"
  | "unit"
  | "stretch"
  | "obstacle"
  | "plan"
  | "tagId"
  | "status"
  | "rank"
>;

/** Time actually spent: on a task, habit, goal or project, or on something
 * unplanned. */
export interface Session {
  id: string;
  taskId?: string;
  habitId?: string;
  goalId?: string;
  projectId?: string;
  /** The block it was planned in. */
  entryId?: string;
  title?: string;
  note?: string;
  startAt: number;
  /** Absent while it runs. */
  endAt?: number;
  createdAt: number;
  updatedAt: number;
}

export type SessionPatch = Patch<
  Session,
  | "taskId"
  | "habitId"
  | "goalId"
  | "projectId"
  | "entryId"
  | "title"
  | "note"
  | "startAt"
  | "endAt"
>;

/** Paused: on hold, kept but not worked on now. */
export type ProjectStatus = "active" | "paused" | "done";

/** Ongoing work without a deadline. Tasks, notes, time blocks and sessions
 * belong to one. */
export interface Project {
  id: string;
  title: string;
  /** What it is and why, in Markdown. */
  description?: string;
  icon: string;
  /** Its picture's version; it shows instead of the icon. */
  image?: number;
  /** Its color; without one it takes its icon's. */
  hue?: number;
  /** The area it belongs to. */
  tagId?: string;
  status: ProjectStatus;
  createdAt: number;
  updatedAt: number;
  closedAt?: number;
}

export type ProjectPatch = Patch<
  Project,
  "title" | "description" | "icon" | "hue" | "tagId" | "status"
>;

/** A thought or idea, in a project or on its own, kept until it becomes a
 * task or is deleted. */
export interface Note {
  id: string;
  projectId?: string;
  text: string;
  createdAt: number;
  updatedAt: number;
}

export type NotePatch = Patch<Note, "projectId" | "text">;
