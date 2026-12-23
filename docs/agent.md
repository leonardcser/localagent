# Planning with the agent

Ask in chat to create tasks and subtasks, record progress, manage habits, plan
around appointments, organize tags and bookmarks, or compare periods. The agent
uses the same records as the app. Device preferences, such as the first
weekday, stay in the browser.

Press stop while the agent works to end its turn. If it hadn't acted yet, your
message comes back to the box to fix and resend. Otherwise what it did stays.

Run one turn from the command line with `localagent agent -m "hello"`, or start
a REPL with `localagent agent`.

## Tools

- `tasks` lists, creates, edits, moves, completes, cancels, reopens or deletes
  tasks. `due` is when you plan to do a task. `deadline` is when it must be
  done, or `eventId` ties it to the start of a calendar event such as an exam.
  Repeating tasks take an RFC 5545 rule and repeat from their schedule or from
  completion. `focus` and `unfocus` make a task one of a day's focus tasks,
  and `focusTarget` sets how many of them win the day. `goalId` links it to a
  goal and `projectId` to a project.
- `calendar` reads the agenda with free gaps and overlaps. It manages events,
  time blocks for tasks, habits and projects, single occurrences of repeating events,
  calendars, `.ics` feeds, imports and CalDAV accounts. A task deadline does
  not reserve time.
- `habits` manages schedules, appearance, quantities, check-ins, days off,
  archives, the daily target and the evening nudge times. Use `delta` to add to an amount or `amount` to
  replace it. Avoid habits record slips with `done: false`.
- `goals` lists, creates and updates goals, logs progress on number goals, and
  closes a period: `achieve`, `next` (on to the next period) or `drop`.
- `projects` lists, creates, edits, pauses, finishes and deletes projects,
  with their open tasks, notes, links and time spent. It can set a project's
  picture to a link's site icon. Active projects are in the system prompt.
- `notes` lists, writes, edits and deletes notes, on a project or on their
  own, and turns a note into a task. Notes, task notes and project
  descriptions mention items as Markdown links like `[title](task:<id>)`,
  which also open the item from the agent's replies.
- `sessions` starts, stops, logs and lists work sessions, with time spent.
- `tags` manages hierarchical tags. A top-level tag is an area with a color.
- `links` manages bookmarks, on a project or on their own.
- `statistics` compares periods with the preceding periods.
- `show` displays tasks, goals or the day's habits as live rows in the reply,
  the same rows the app uses. You can check them off right there, and they
  update when the items change. During a call they also appear on the call
  screen.

Connecting a CalDAV account needs a password, and uploading a project picture
needs a file, so both happen in the app only.

## Batches

For a single change or a batch, use `items`. For example, with `tasks`:

```json
{"items":[{"action":"create","title":"Review notes"},{"action":"create","title":"Buy coffee"}]}
```

Each item runs independently, in order, up to 100. Results are indexed from
zero. Retry only failures. Use returned IDs in later calls to link records.
Local dates default to server time. Pass `timezone`, such as `Europe/Zurich`,
when needed. "Today" is the day that counts: until the day ends (04:00 by
default, see [Today](guide/today.md#when-the-day-ends)), it is still the day
before, and the time note tells the agent so. Calendar and session ranges use
clock dates.

## Check-ins

Check-ins are opt-in proactive turns (see [Configuration](config.md)). They
fetch Hacker News and Hugging Face stories and can suggest a nearby habit goal
in the evening, within the normal notification budget. Run one by hand with
`localagent checkin`.

## Dictation

Use the microphone button to dictate a message. Audio streams to the server
as you speak and a preview appears after about two seconds. Recent words can
change as you continue, because later speech helps recognize earlier words.
Pausing to think is fine, and any language the speech service supports works.
**Stop and edit** adds the finished text to your draft. **Send** waits for
the final words before sending. Live text is never sent to the agent.

The browser also keeps a recording in memory. If streaming fails, keep
talking. When you stop, the browser uploads the recording in order, in
smaller files for long messages. If an upload fails, **Retry** resumes at
that file and returns the text for review without sending it. Retry before
closing or reloading the page, or discard the recording.

## Voice calls

**Read aloud** speaks the message without Markdown formatting, emoji or
link destinations. It skips fenced code and struck-out text. Chat keeps
the original formatting, including links you can open.

Use the phone button in chat for a hands-free call. Each call starts a
new session, even when the model is already loaded. A short chime plays
once the voice engine is ready to listen. If speech arrives in a burst, it
plays in order. You can talk over the assistant to interrupt playback
without stopping the task. Ask about tasks, habits or goals and they appear on
the call screen while the assistant sums them up.

Captions appear as you speak. With transcription configured, each line can
be corrected after a pause. The assistant listens directly to your audio and
does not wait for these edits. Corrections update the call transcript, not
what the agent is asked to do.

AmphionLive handles conversation and delegates requests to the same agent as
text chat. The agent gets the request, not the captions. Requests run in the
background, in order, so you can keep talking or ask for more. The call screen
lists the last three and shows if they are waiting, working or done. Each
result is spoken once, when neither of you is talking. Say "let me think" and
results wait until you speak again. If you interrupt a result, it is not
repeated, but you can ask about it or read it in chat.

The voice model starts each call fresh, but the agent remembers earlier chats
and calls. Delegated requests and results appear in chat, including work that
finishes after hang-up. A correction runs after earlier requests, so it can
refer to the record they created. Ask to cancel pending work explicitly.
Cancellation cannot undo completed changes.

To find out why a call went wrong, look in `calls/` in the data directory. It
holds one timeline for each of the last 50 calls: captions, requests, results
and engine lag, without audio.

## Memory

Text chat and voice share one history. A short transcript of the latest call
is saved for follow-ups, not posted as chat messages. CLI and scheduled events
keep independent histories. Before summarizing older exchanges, the agent tries
to save important details to daily notes in `workspace/memory`.
