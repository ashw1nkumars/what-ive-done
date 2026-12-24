# what-ive-done

A flight recorder for Claude Code. It stores every hook event of a session in a SQLite file inside your project, so you can see afterwards exactly what the agent did. Secrets are redacted before anything touches disk.

<p align="center"><img src="docs/identity/v2/reel.svg" alt="what-ive-done identity reel" width="100%"></p>

Identity reel, also as [MP4](docs/identity/v2/reel.mp4). The first cut is kept in [docs/identity](docs/identity).

The binary is `wid`. It observes and records, and never interferes: `wid record` always exits 0 and prints nothing, so it cannot change what the agent does.

## Quick start

```sh
(cd web && npm ci && npm run build)   # the replay UI is embedded at compile time
cargo install --path .                # installs the `wid` binary
cd your-project
wid init --local             # database, .gitignore entry, hooks in .claude/settings.local.json
```

Use Claude Code as usual. Then:

```sh
wid sessions                 # one row per session
wid timeline <session>       # every event, in order
wid actions <session>        # each tool call: duration, outcome, input, result
wid stats                    # per-tool counts, failure rate, median and p95
wid serve                    # replay UI at http://127.0.0.1:7878 (read-only)
wid doctor                   # check the database, hooks and binary path agree
```

Session arguments accept a unique prefix of the id.

`wid init` without `--local` writes `.claude/settings.json`, which is usually committed. The hook command contains the absolute path of the binary, so `--local` is the better choice unless everyone on the project installs wid in the same place. Running `init` again is safe: it keeps every other setting and hook, updates its own entries if the binary moved, and refuses to touch a settings file that is not valid JSON.

## Commands

| Command | What it does |
| --- | --- |
| `init [--local]` | Create `.wid/events.db`, add `.wid/` to `.gitignore`, merge hook entries into the settings file. |
| `record` | Read one hook payload on stdin and store it. Always exits 0, never writes to stdout; failures go to `.wid/errors.log`. |
| `sessions` | List sessions with start time, duration, event count and tool-call count. |
| `timeline <session>` | One line per event. |
| `actions <session>` | Pair each tool's start and finish events into one action. |
| `stats [<session>]` | Per tool: calls, failures, failure rate, median and p95 duration. |
| `export [--session S] --format jsonl` | One JSON object per event, payload embedded. |
| `serve [--port N]` | Replay UI and JSON API, read-only, bound to 127.0.0.1. Port 0 picks a free one. |
| `doctor` | Report `ok`, `warn` or `FAIL` for the database, config, error log, hooks and binary path. Exits 1 on any failure. |

`record` finds its data directory from `CLAUDE_PROJECT_DIR`, then the payload's `cwd`, then the working directory, walking up to the nearest `.wid`. In a project without one it does nothing.

## Replay UI

`wid serve` opens a local web app for exploring a session. It is a single binary: the React app in `web/` is built to one HTML file and embedded at compile time.

![Replaying a session: activity heatmap, two-line transcript and an edit shown as a diff](docs/img/replay-diff.png)

- **Summary**: the session as one sentence, such as "8 minutes. 105 tool calls, 7 failed. Mostly Bash.", with the prompt under it.
- **Activity band**: one cell per tool call, colored by tool, stacked by time. Failures carry an outline, so they do not rely on color. Click or drag to scrub; hover for tool, time and duration.
- **Transcript**: each call is two lines, `Tool(args)` with its duration, then a one-line result such as "created, 41 lines". Prompts, stops and permission events are separator rows. Rows after the playhead are dimmed, and long sessions are windowed.
- **Replay**: play, pause and step, with speeds from 1x to 30x. Replay follows the real gaps between steps, compressed by the speed and capped so an idle minute never stalls it.
- **Detail**: tabs for Changes (a line diff built from the tool's old and new strings, full content for writes), Input, Result and Raw, with the tool-use id one click from your clipboard.
- **Filters**: tool chips with counts, an Events menu, and free text search.
- **Keyboard**: `J` and `K` step, `Space` plays or pauses, `/` searches, `?` lists the shortcuts.
- **Small screens**: the session list becomes a dropdown, the band scrolls inside itself, and the detail opens as a full-height sheet.

![Filtering to failures](docs/img/replay-failures.png)

- **Insights**: time by tool, failure rate rings, the ten slowest actions (click one to jump to it in the replay) and a per-tool table with median and p95.

![Insights for a session](docs/img/insights.png)

- **Live**: the Live toggle polls every two seconds and follows a session that is still being recorded, staying on the newest step unless you move away. A small ring pulses while events arrive.

The screenshots above come from a synthetic session, never real data (see below). `scripts/screenshots.mjs` regenerates them, along with the mobile views in `docs/img/`.

### JSON API

All routes are `GET` and read-only; errors are `{"error": "..."}` with status 400 or 404. Session ids may be a unique prefix.

| Route | Returns |
| --- | --- |
| `/api/sessions` | Sessions with counts, failed count, first prompt and cwd. |
| `/api/sessions/{id}/events?offset=&limit=&payload=1` | Events, paged (default 200, max 1000). Slim rows with a one-line label; `payload=1` adds the redacted payload. |
| `/api/sessions/{id}/actions` | Tool calls with outcome and duration. |
| `/api/sessions/{id}/actions/{tool_use_id}` | One call with the raw tool input, response, error and denial reason. |
| `/api/sessions/{id}/stats` | Per-tool calls, failures, total, median and p95, plus the ten slowest actions. |

## Synthetic session

`scripts/synth_session.py` invents a realistic session (a fictional project, 233 events, failing tests, edits and writes, a denied command, an interrupt, a subagent and a fake secret that gets redacted) and records it through `wid record`. It is deterministic and reads no real data. The tests and the screenshots use it.

```sh
wid init
python3 scripts/synth_session.py --wid "$(command -v wid)" --project .
wid serve
```

To lay the events out over a realistic span, `wid record` honours `WID_RECORD_TS_MS`, an override of the receive time. Hooks never set it.

## Hook contract

Checked against the official Claude Code hooks documentation (code.claude.com/docs/en/hooks) while building this. A hook receives one JSON object on stdin containing `hook_event_name`, `session_id`, `cwd` and `transcript_path`, plus event-specific fields; tool events add `tool_name`, `tool_input` and `tool_use_id`, and post-tool events add `tool_response` or `error` and an optional `duration_ms`. `PostToolUse` passes the tool's structured output (for `Bash`: `stdout`, `stderr`, `interrupted`, `isImage`), while `PostToolBatch` passes the serialized result the model saw. Events inside a subagent carry `agent_id` and `agent_type`. A failed tool is reported as a separate `PostToolUseFailure` event. Exit 0 with empty stdout changes nothing for any event, while exit 2 can block some events, which is why `record` never exits non-zero. Hooks are configured as event, then matcher group, then a `hooks` list of `{"type": "command", "command": ...}`.

`record` accepts any payload that has a `hook_event_name`, so events added to Claude Code later are stored without changes. `init` installs these by default: `SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PermissionRequest`, `PermissionDenied`, `Notification`, `Stop`, `StopFailure`, `SubagentStart`, `SubagentStop`, `PreCompact`, `PostCompact`. Add other events to the settings file by hand using the same command.

## Data model

One SQLite file, `.wid/events.db`, in WAL mode. The schema version is kept in `PRAGMA user_version` and upgraded by forward migrations on open; a database written by a newer build is refused.

Table `events` (append-only):

| Column | Meaning |
| --- | --- |
| `id` | Insertion order, used to break timestamp ties. |
| `session_id` | From the payload; `unknown` if absent. |
| `event` | `hook_event_name`. |
| `tool_name`, `tool_use_id` | Present on tool events. `tool_use_id` joins start and finish. |
| `ts_ms` | Milliseconds since the Unix epoch when `record` received the event. |
| `cwd` | From the payload. |
| `duration_ms` | Tool time reported by the agent on post-tool events. |
| `agent_id` | Set on events that happen inside a subagent. |
| `prompt_id` | Groups the events of one user turn. |
| `payload` | The full redacted payload as JSON text. |

An action is a `PreToolUse` joined with the `PostToolUse`, `PostToolUseFailure` or `PermissionDenied` that shares its `tool_use_id`. Its outcome is `ok`, `failed`, `interrupted`, `denied`, or `pending` when no finish event was recorded. Duration is the agent-reported `duration_ms` when present, otherwise the difference between the two receive times. In `stats`, failure rate is failed plus interrupted calls over all calls of that tool.

`.wid/` also holds `errors.log` (one line per recorder failure) and an optional `config.toml`.

## Privacy model

Everything stays on your machine, in `.wid/`, which `init` adds to `.gitignore`. Nothing is sent anywhere. `serve` binds to 127.0.0.1, answers `GET` only, opens the database read-only and rejects requests whose `Host` header is not loopback.

Redaction is on by default and runs on the parsed payload before anything is extracted or written, so neither the stored JSON nor the extracted columns can carry the original value. Matches are replaced with a typed marker such as `[REDACTED:github-token]`. Built-in rules cover:

- AWS access keys, Google API keys, GitHub tokens (including fine-grained), Slack tokens, `sk-` style API keys
- JWTs, PEM private key blocks, `Bearer` credentials, passwords inside URLs
- `NAME=value` pairs whose name contains secret, token, password, api key, access key, private key, credential or authorization
- string values under JSON keys with those same names

A payload that cannot be parsed is dropped, never stored raw. If `.wid/config.toml` is broken, the problem is logged and the built-in rules still apply.

Extra patterns and the off switch live in `.wid/config.toml`:

```toml
[redaction]
enabled = true            # default; false stores payloads as received

[[redaction.pattern]]
name = "ticket"           # becomes [REDACTED:ticket]
regex = "ACME-[0-9]{4}"   # Rust regex syntax
```

## Limits

- Redaction is pattern based and best effort. A secret in a format no rule knows, or one that is split across fields, is stored as is. Review `wid export` output before sharing it.
- Redaction removes secrets, not sensitive content. Prompts, file contents and command output are stored in full and in plain text, so treat `.wid/` like your shell history.
- There is no size cap or pruning. Large tool responses make the database grow; delete `.wid/events.db` to start over.
- Timestamps are when `record` received the event, not when the agent produced it. Hooks that run in parallel can be recorded slightly out of order.
- `serve` has no authentication. Other local users on a shared machine can reach the port while it runs.
- CI runs on Linux only; development was done on macOS. Windows is untested.

## Performance

`record` is a short-lived process that runs on every hook. Measured on the development machine with a release build over 100 runs of one `PostToolUse` payload, including process start: median 4.8 ms, p95 5.5 ms.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                       # needs python3 for the synthetic session

cd web
npm ci
npm run lint && npm test && npm run build
npm run dev                      # Vite dev server, proxies /api to wid serve on port 7878
```

Without `web/dist/index.html`, `cargo build` embeds a stub page, so the Rust crate builds and tests without Node. CI builds the web app first, then runs the Rust checks.

Integration tests run the real binary in temporary directories against fixtures in `tests/fixtures`, one per documented hook event, and against the synthetic session. Fake secrets in tests are assembled at runtime so no token-shaped string is committed.

## License

MIT.
