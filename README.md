# what-ive-done

A flight recorder for Claude Code. It stores every hook event of a session in a SQLite file inside your project, so you can see afterwards exactly what the agent did. Secrets are redacted before anything touches disk.

The binary is `wid`. It observes and records, and never interferes: `wid record` always exits 0 and prints nothing, so it cannot change what the agent does.

## Quick start

```sh
cargo install --path .        # or: cargo build --release
cd your-project
wid init --local             # database, .gitignore entry, hooks in .claude/settings.local.json
```

Use Claude Code as usual. Then:

```sh
wid sessions                 # one row per session
wid timeline <session>       # every event, in order
wid actions <session>        # each tool call: duration, outcome, input, result
wid stats                    # per-tool counts, failure rate, median and p95
wid serve                    # read-only timeline at http://127.0.0.1:7878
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
| `serve [--port N]` | Read-only web timeline, bound to 127.0.0.1. Port 0 picks a free one. |
| `doctor` | Report `ok`, `warn` or `FAIL` for the database, config, error log, hooks and binary path. Exits 1 on any failure. |

`record` finds its data directory from `CLAUDE_PROJECT_DIR`, then the payload's `cwd`, then the working directory, walking up to the nearest `.wid`. In a project without one it does nothing.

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
cargo test
```

Integration tests run the real binary in temporary directories against fixtures in `tests/fixtures`, one per documented hook event. Fake secrets in tests are assembled at runtime so no token-shaped string is committed.

## License

MIT.
