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

## Coding sessions

With a [coding node](config.md#coding-nodes), ask in chat or by voice:

- “What projects are active in agent mux?”
- “Which coding sessions on dev need my attention?”
- “Which idle sessions finished? What did the latest one say?”
- “Read session 13's last answer word for word.”
- “Ask the parser session what's left without interrupting it.”
- “Queue a documentation pass.” Or “Steer the current turn to focus on tests.”
- “Notify me when session 13 finishes.” Or “Watch every turn in this project.”
- “What's waiting for permission? What happened on turn 7 of session 13?”
- “Close session 13.” Or “Remove the parser session.”
- “Which projects can I start on dev? Start a session in demo to review tests.”

`coding_sessions` lists live, opted-in smelt sessions, not the planner's time
records. The session number names one session, not its list position. It stays
the same when smelt, the node or the gateway restarts, and is never reused.
“Active projects” can include both planner projects and live coding projects.
“Agent mux” refers to the coding sessions only, not a separate connection.
Project lookup prefers the exact name, then ignores spaces, dashes, underscores
and dots (for example, “remote configs” matches `remote-configs`). If several
names match, use the exact spelling or a session number.

- `list` can filter by `node`, `project` and `status` (`running`, `idle`,
  `waiting`, `completed`, `interrupted`, `needs_attention`). `sort: active`
  orders by latest status update. `sort: finished` orders sessions by their
  last turn's actual end time, including failures and cancellations, even if a
  new turn has started. Use `turn` with `last_finished_turn` for that exact
  outcome and retained answer. `limit` applies across machines.
- `get` asks the live owner for status, active turn, queue depth, context
  usage and recorded cost. `last` retrieves the last recorded assistant answer;
  it may precede a running turn. `messages` reads recent conversation history.
- `ask` sends a new side question to the active model. It costs tokens but
  uses no tools and doesn't change history. `submission` checks a specific
  receipt using the ID from `send` or the session's `tracking` list.
- `watch` follows a session, a project's currently open sessions, or all
  current sessions (`all: true`). It reports the next finished turn per
  session, or every turn with `continuous: true`. `watches` lists them;
  `unwatch` stops one by session number. These work on read-only nodes.
  Watches survive restarts of the gateway and of smelt, and catch up on
  reconnect. smelt keeps the results of the latest 128 turns with the session.
  LocalAgent reports a gap instead of guessing which answer it missed. Once a
  session has been gone for five minutes, it counts as closed and the watch
  ends with a notice.
  A watched turn submitted by LocalAgent produces one completion notice.
- `requests` inspects pending smelt permissions. If signing is configured,
  chat and voice show a separate **Allow once** / **Deny** card while the
  request is live. Only a tap signs a decision. During a call the assistant
  says that a card is waiting. The card disappears on every device while smelt
  processes the answer. A terminal can answer first.
- `projects` lists the projects each node can start a session in. A spoken name
  such as “harness lab” finds `harness-lab`; if two fit, the assistant asks. To
  start a headless worker, use
  `coding_control` with `{"start":{"node":"dev","project":"demo","text":"Review tests"}}`.
  The first instruction is optional. The confirmation covers both actions.
  If the launch reply is lost, LocalAgent checks for that exact worker on
  reconnect and reports its session number. It never repeats the launch or
  sends a missed first instruction. Check sessions before trying again.

Chat gives the key result first. Voice defaults to one or two short sentences.
Ask for details or exact wording when you want them.

`coding_control` is opt-in. Check the proposed action in chat or on the call
screen, then tap **Allow once** or **Decline** within 90 seconds. During a
call you can also [answer by voice](#confirm-by-voice). Pending
confirmations survive a page reload, not a gateway restart. They aren't saved
as chat messages. Sending queues a new turn. Steering and cancelling apply only
to the exact active turn; withdrawing targets one submission. Closing shuts
down an idle session and takes it off the list. Its conversation stays saved in
smelt. A session with work, unsaved changes or a draft in its terminal stays
open, as does an ephemeral or read-only one. This does not
approve smelt permission requests. Stopping LocalAgent or hanging up doesn't
cancel work already sent.

For a quick command use `{"session":1,"change":{"action":"send","text":"Run ls"},"wait":true}`.
LocalAgent waits up to 15 seconds for that exact submission, in chat and by
voice. A quick result comes back directly. A timeout leaves the task running,
just like omitting `wait`. Background results go to chat. During a call, the
assistant also says which task finished. Use `ask` only for questions that
don't need tools.

LocalAgent saves a retry key before sending, then tracks the submission ID
issued by smelt. If the acknowledgment is lost, it looks up that key in the
same session without resending. Once known, only the exact submission ID is
used, even after a restart. LocalAgent reports the outcome in chat
and by Web Push when enabled. If the receipt is unavailable, check the session
before resending. A finished turn doesn't imply the whole project is done.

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
the call screen while the assistant names them. For a long list it gives the
count and the most important ones, and offers the rest.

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

The voice model sometimes answers a request itself, or says it can't do it. So
when you say something it doesn't delegate, the agent's model reads the end of
the call after a two-second silence. If you asked for something, the request
goes to the agent like any other. This check uses your transcribed words, and
costs one short model call.

### Confirm by voice

When a [coding action](#coding-sessions) needs your approval, the assistant
says what it is about to do and asks if it should go ahead. Say “yes” or “no”,
or tap the card. Only a clear yes counts, in English, French, German, Italian
or Spanish, and only as the first thing you say after the question. “Okay” and
“go ahead” aren't enough on their own. After anything unclear, or if you
interrupt before hearing what it is about, it asks again until the 90 seconds
are over. LocalAgent reads the answer from your transcribed words, not from the
voice model, and ignores its own question if the microphone picks it up. Long
instructions are read in part and shown in full on the call screen. smelt's own
permission requests are announced but always need a tap.

The voice model starts each call fresh, but the agent remembers earlier chats
and calls. Delegated requests and results appear in chat, including work that
finishes after hang-up. A correction runs after earlier requests, so it can
refer to the record they created. Ask to cancel pending work explicitly.
Cancellation cannot undo completed changes.

To find out why a call went wrong, look in `calls/` in the data directory. It
holds one timeline for each of the last 50 calls: the voice model's prompt,
captions, requests, results and engine lag, without audio. A request that the
voice model missed is a `request.recovered` line. A last line of
`engine.closed` means the voice engine dropped the call.

## Memory

Text chat and voice share one history. A short transcript of the latest call
is saved for follow-ups, not posted as chat messages. CLI and scheduled events
keep independent histories. While summarizing older exchanges, the agent tries
to save important details to daily notes in `workspace/memory`. Long chats are
summarized in the background after a turn, so the next message doesn't wait.
