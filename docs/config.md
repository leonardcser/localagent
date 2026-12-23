# Configuration

## Data directory

`LOCALAGENT_HOME` defaults to `.localagent` in the working directory. Start
with a fresh directory. It holds `config.json`, `localagent.sqlite`, uploads,
voice call timelines in `calls`, and a `workspace` for memory and skills. Run one gateway per data directory.

## config.json

```json
{
  "listen": "127.0.0.1:18791",
  "api_base": "http://127.0.0.1:11434/v1",
  "provider": "openai-compatible",
  "model": "llama3.2:latest",
  "key_env": "",
  "max_iterations": 20,
  "max_tokens": 8192,
  "temperature": 0.7,
  "active_hours": [8, 22],
  "checkin_minutes": 0,
  "max_daily_messages": 3
}
```

`LOCALAGENT_LISTEN`, `LOCALAGENT_API_BASE` and `LOCALAGENT_MODEL` override
these values.

- `key_env`: for authenticated providers, the name of the environment variable
  that holds the key.
- `max_iterations`: model rounds per turn, not counting transport retries,
  context recovery and summaries.
- `context_window`: your model's context size in tokens. Compaction starts at
  75% of it. Without it, the threshold is 16,384 estimated prompt tokens.
- `checkin_minutes`: interval between check-ins. `0` turns them off.
- `active_hours`: the local hours when check-ins may run.
- `max_daily_messages`: cap on delivered check-ins per day. Skips and
  reminders don't count.

## Reminders

Reminders use the gateway's local timezone. A task reminder counts back from
its planned time. Date-only tasks are planned at 06:00 and only take reminders
of a day or more. An event reminder counts back from its start.

Scheduled events relay the saved message without running tools.

## Optional services

These keys take objects with `url`, `key_env`, `model` and `user`:

- `image`: image service base URL and default generation model.
- `pdf`, `stt`: multipart upload endpoints. For live dictation, proxy WebSocket
  upgrades on `/api/transcribe` as well as POST uploads. The gateway sends
  WAV clips of up to about 20 seconds to `stt` and expects a JSON `text` field. The gateway detects
  speech with Earshot on the CPU. The same endpoint accepts WebM or MP4
  backups if streaming fails. The browser starts a new file after 10 minutes
  or 12 MiB, whichever comes first.
- `tts`: OpenAI speech endpoint. `user` is the voice.
- `voice.url`: trusted AmphionLive 1.0 WebSocket endpoint, for example
  `ws://ai:8203/ws`. Use the 9B server in delegation mode with `--user-asr`
  for captions, `--continuation` for long calls and `--no-memory-tool`.
  The gateway sends microphone audio and agent results to this endpoint.
  PCM16 is 16 kHz up and 48 kHz down. The server selects the model and voice.
  When `stt.url` is configured, the gateway also sends completed speech
  segments to that endpoint to refine live captions. Use a trusted server
  supporting OpenAI multipart WAV uploads and `stream=true` transcription
  deltas, such as vLLM with Whisper Large V3. Set `stt.model` to select a model
  or leave it empty for the router default. Without `stt`, calls use native
  captions only. `tts` is for read-aloud, not live calls. The server must
  support spoken results (`result_speech` in `session.ready`).
- `location`: Home Assistant base URL, with the entity ID in `user`.

The gateway resumes queued image requests on restart. The image provider must
honor `Idempotency-Key` to avoid repeating a render after a crash.

## Web Push

Put a private P-256 VAPID key in `vapid.pem` in the data directory, outside the
agent workspace, and serve the app over HTTPS. Push delivery is best effort.
