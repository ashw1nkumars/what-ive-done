#!/usr/bin/env python3
"""Record a synthetic Claude Code session through `wid record`.

Everything here is invented: a fictional project, fictional code, a seeded
random generator. No real session data is read or written.

    scripts/synth_session.py --wid target/release/wid --project /tmp/demo
"""
import argparse
import json
import os
import random
import subprocess
import sys

CWD = "/work/acme-api"
SESSION = "synth-0001-acme-api-retry"


def fake_token():
    # Assembled at runtime so no token-shaped string sits in the repository.
    return "gh" + "p_" + "q7Lm2" * 7 + "Z"


EDITS = [
    ("src/acme/http.py",
     "def fetch(url):\n    resp = session.get(url, timeout=5)\n    resp.raise_for_status()\n    return resp.json()\n",
     "def fetch(url, retries=3):\n    last = None\n    for attempt in range(retries):\n        try:\n            resp = session.get(url, timeout=5)\n            resp.raise_for_status()\n            return resp.json()\n        except requests.RequestException as exc:\n            last = exc\n            time.sleep(backoff(attempt))\n    raise last\n"),
    ("src/acme/http.py",
     "import requests\n",
     "import time\n\nimport requests\n\nfrom acme.backoff import backoff\n"),
    ("src/acme/config.py",
     "TIMEOUT = 5\n",
     "TIMEOUT = 5\nMAX_RETRIES = 3\nBACKOFF_BASE = 0.2\n"),
    ("src/acme/http.py",
     "def fetch(url, retries=3):",
     "def fetch(url, retries=MAX_RETRIES):"),
    ("tests/test_http.py",
     "def test_fetch_ok(mock_session):\n    assert fetch(URL) == {\"ok\": True}\n",
     "def test_fetch_ok(mock_session):\n    assert fetch(URL) == {\"ok\": True}\n\n\ndef test_fetch_retries_then_succeeds(mock_session):\n    mock_session.get.side_effect = [Timeout(), Timeout(), ok_response()]\n    assert fetch(URL) == {\"ok\": True}\n    assert mock_session.get.call_count == 3\n\n\ndef test_fetch_gives_up(mock_session):\n    mock_session.get.side_effect = Timeout()\n    with pytest.raises(Timeout):\n        fetch(URL, retries=2)\n"),
    ("src/acme/backoff.py",
     "    return BACKOFF_BASE * (2 ** attempt)\n",
     "    jitter = random.uniform(0, BACKOFF_BASE)\n    return BACKOFF_BASE * (2 ** attempt) + jitter\n"),
    ("README.md",
     "## Usage\n",
     "## Retries\n\n`fetch` retries failed requests up to `MAX_RETRIES` times with\nexponential backoff and jitter.\n\n## Usage\n"),
    ("src/acme/config.py",
     "MAX_RETRIES = 3\n",
     "MAX_RETRIES = int(os.environ.get(\"ACME_MAX_RETRIES\", \"3\"))\n"),
    ("src/acme/config.py",
     "TIMEOUT = 5\n",
     "import os\n\nTIMEOUT = 5\n"),
    ("src/acme/client.py",
     "    def get_user(self, uid):\n        return fetch(f\"{self.base}/users/{uid}\")\n",
     "    def get_user(self, uid: int) -> dict:\n        return fetch(f\"{self.base}/users/{uid}\", retries=self.retries)\n"),
    ("src/acme/errors.py",
     "class AcmeError(Exception):\n    pass\n",
     "class AcmeError(Exception):\n    pass\n\n\nclass RetriesExhausted(AcmeError):\n    def __init__(self, attempts, last):\n        super().__init__(f\"gave up after {attempts} attempts: {last}\")\n        self.attempts = attempts\n        self.last = last\n"),
    ("src/acme/http.py",
     "    raise last\n",
     "    raise RetriesExhausted(retries, last)\n"),
    ("tests/test_http.py",
     "from acme.http import fetch\n",
     "from acme.errors import RetriesExhausted\nfrom acme.http import fetch\n"),
]

WRITES = [
    ("src/acme/backoff.py",
     "import random\n\nfrom acme.config import BACKOFF_BASE\n\n\ndef backoff(attempt):\n    return BACKOFF_BASE * (2 ** attempt)\n"),
    ("CHANGELOG.md", "# Changelog\n\n## Unreleased\n\n- Retry failed HTTP requests with exponential backoff.\n"),
]

GREP = [("def fetch", "src"), ("requests.get", "src"), ("TIMEOUT", "src"), ("class .*Error", "src"),
        ("retry", "docs"), ("session", "tests")]
READS = ["src/acme/http.py", "src/acme/config.py", "tests/test_http.py", "src/acme/client.py",
         "pyproject.toml", "src/acme/errors.py", "README.md", "tests/conftest.py"]
GLOBS = ["src/**/*.py", "tests/test_*.py", "docs/*.md"]

FAIL_TEXT = [
    "Exit code 1\n=== FAILURES ===\n___ test_fetch_retries_then_succeeds ___\nE   NameError: name 'MAX_RETRIES' is not defined\n1 failed, 14 passed in 2.31s",
    "Exit code 1\nsrc/acme/http.py:12:5: F821 undefined name 'time'\nFound 1 error.",
    "Exit code 1\n=== FAILURES ===\n___ test_fetch_gives_up ___\nE   AssertionError: assert 3 == 2\n1 failed, 15 passed in 2.44s",
]


class Session:
    def __init__(self, wid, project, seed):
        self.wid, self.project = wid, project
        self.rng = random.Random(seed)
        self.clock = 1_797_000_000_000  # fixed, so output is reproducible
        self.n = 0
        self.tool_n = 0
        self.prompt = 0
        self.agent = None

    def emit(self, name, **fields):
        payload = {"session_id": SESSION, "transcript_path": CWD + "/.t.jsonl", "cwd": CWD,
                   "prompt_id": f"prompt-{self.prompt}", "hook_event_name": name}
        if self.agent:
            payload.update(agent_id=self.agent, agent_type="Explore")
        payload.update(fields)
        env = dict(os.environ, CLAUDE_PROJECT_DIR=self.project, WID_RECORD_TS_MS=str(self.clock))
        subprocess.run([self.wid, "record"], input=json.dumps(payload).encode(), env=env, check=True)
        self.n += 1

    def wait(self, lo, hi):
        self.clock += self.rng.randint(lo, hi)

    def tool(self, name, tool_input, response=None, error=None, dur=(10, 60), interrupt=False,
             denied=None, think=(900, 7000)):
        self.tool_n += 1
        tid = f"toolu_{self.tool_n:04d}"
        self.wait(*think)
        self.emit("PreToolUse", permission_mode="default", tool_name=name, tool_input=tool_input, tool_use_id=tid)
        if denied:
            self.wait(5, 40)
            self.emit("PermissionDenied", tool_name=name, tool_input=tool_input, tool_use_id=tid, reason=denied)
            return
        ms = self.rng.randint(*dur)
        self.wait(ms, ms)
        if error is not None:
            self.emit("PostToolUseFailure", tool_name=name, tool_input=tool_input, tool_use_id=tid,
                      error=error, is_interrupt=interrupt, duration_ms=ms)
        else:
            self.emit("PostToolUse", tool_name=name, tool_input=tool_input, tool_response=response,
                      tool_use_id=tid, duration_ms=ms)

    def read(self, path):
        body = "\n".join(f"{i}\t# {path} line {i}" for i in range(1, self.rng.randint(20, 90)))
        self.tool("Read", {"file_path": f"{CWD}/{path}"},
                  {"type": "text", "file": {"filePath": f"{CWD}/{path}", "content": body}}, dur=(4, 45))

    def grep(self):
        pat, where = self.rng.choice(GREP)
        hits = "\n".join(f"{where}/acme/mod{i}.py:{self.rng.randint(3, 80)}: {pat}" for i in range(self.rng.randint(1, 5)))
        self.tool("Grep", {"pattern": pat, "path": f"{CWD}/{where}"}, {"mode": "content", "content": hits}, dur=(18, 220))

    def glob(self):
        pat = self.rng.choice(GLOBS)
        self.tool("Glob", {"pattern": pat}, {"filenames": [f"{CWD}/src/acme/mod{i}.py" for i in range(3)]}, dur=(6, 40))

    def bash(self, cmd, out="", fail=None, dur=(40, 400), interrupt=False):
        inp = {"command": cmd, "description": cmd.split("&&")[0][:40]}
        if self.rng.random() < 0.3:
            self.wait(300, 900)
            self.emit("PermissionRequest", tool_name="Bash", tool_input=inp)
        if fail:
            self.tool("Bash", inp, error=fail, dur=dur, interrupt=interrupt)
        else:
            self.tool("Bash", inp, {"stdout": out, "stderr": "", "interrupted": False, "isImage": False}, dur=dur)


    def edit(self, i, fail=False):
        path, old, new = EDITS[i]
        inp = {"file_path": f"{CWD}/{path}", "old_string": old, "new_string": new}
        if fail:
            self.tool("Edit", inp, error="String to replace not found in file.", dur=(5, 20))
        else:
            self.tool("Edit", inp, {"filePath": f"{CWD}/{path}", "type": "update"}, dur=(8, 35))

    def write(self, i):
        path, content = WRITES[i]
        self.tool("Write", {"file_path": f"{CWD}/{path}", "content": content},
                  {"filePath": f"{CWD}/{path}", "type": "create"}, dur=(8, 30))

    def explore(self, n):
        for _ in range(n):
            self.rng.choice([self.grep, self.glob, lambda: self.read(self.rng.choice(READS)),
                             lambda: self.read(self.rng.choice(READS))])()

    def turn(self, text):
        self.prompt += 1
        self.wait(4000, 20000)
        self.emit("UserPromptSubmit", permission_mode="default", prompt=text)

    def finish_turn(self, msg):
        self.wait(1500, 6000)
        self.emit("Stop", stop_hook_active=False, last_assistant_message=msg, background_tasks=[], session_crons=[])

    def subagent(self, steps):
        self.agent = "agent-explore-1"
        self.wait(800, 2000)
        self.emit("SubagentStart")
        for _ in range(steps):
            self.rng.choice([self.grep, self.glob, lambda: self.read(self.rng.choice(READS))])()
        self.wait(1000, 3000)
        self.emit("SubagentStop", stop_hook_active=False, agent_transcript_path=CWD + "/.a.jsonl",
                  last_assistant_message="Mapped the HTTP client and its call sites.",
                  background_tasks=[], session_crons=[])
        self.agent = None

    def run(self):
        self.emit("SessionStart", source="startup", model="synthetic-model")
        self.emit("InstructionsLoaded", file_path=CWD + "/CLAUDE.md", memory_type="Project", load_reason="session_start")

        self.turn("Our fetch() helper gives up on the first timeout. Add retries with exponential backoff and tests.")
        self.subagent(9)
        self.explore(10)
        for p in ["src/acme/http.py", "src/acme/config.py", "tests/test_http.py"]:
            self.read(p)
        self.grep(); self.glob()
        self.bash("git status --short", out=" M README.md\n")
        self.bash("python -m pytest -q", out="15 passed in 2.1s\n", dur=(1800, 2600))
        self.write(0)
        self.edit(0); self.edit(2); self.edit(3, fail=True); self.edit(3)
        self.bash("python -m pytest -q tests/test_http.py", fail=FAIL_TEXT[0], dur=(2100, 3200))
        self.read("src/acme/http.py"); self.edit(1)
        self.bash("ruff check src", out="All checks passed!\n", dur=(150, 600))
        self.bash("python -m pytest -q", out="15 passed in 2.4s\n", dur=(2000, 2900))
        self.finish_turn("Added retry with exponential backoff to fetch().")

        self.turn("Now cover it with tests, and check the curl against the staging endpoint.")
        self.explore(9)
        self.read("tests/conftest.py"); self.edit(4)
        self.bash("python -m pytest -q tests/test_http.py", fail=FAIL_TEXT[2], dur=(2200, 3000))
        self.read("src/acme/backoff.py")
        self.edit(5)
        self.bash("python -m pytest -q tests/test_http.py", out="17 passed in 2.6s\n", dur=(2200, 3000))
        self.bash(f"curl -sS -H 'Authorization: Bearer {fake_token()}' https://staging.acme.test/v1/health",
                  out='{"status":"ok"}', dur=(120, 900))
        self.tool("Bash", {"command": "rm -rf build dist .venv"}, denied="[Irreversible Local Destruction]")
        self.bash("pip install -e . && python -m pytest -q", fail=FAIL_TEXT[1], dur=(4000, 9000))
        self.bash("ruff check src --fix", out="Fixed 1 error.\n", dur=(150, 500))
        self.bash("sleep 600 && echo done", fail="Command interrupted by user", dur=(5000, 12000), interrupt=True)
        self.emit("Interrupt", source="user", reason="stop", via="terminal")
        self.finish_turn("Tests added and passing; staging health check returned ok.")

        self.turn("Document it and add a changelog entry.")
        self.explore(6)
        self.edit(6); self.write(1)
        self.tool("WebFetch", {"url": "https://docs.acme.test/retries", "prompt": "summarise"},
                  {"result": "Retries use exponential backoff with jitter.", "code": 200}, dur=(400, 1800))
        self.grep(); self.read("README.md")
        self.bash("git diff --stat", out=" 5 files changed, 61 insertions(+), 4 deletions(-)\n")
        self.emit("Notification", message="Claude needs your permission to use Bash", notification_type="permission_prompt")
        self.bash("python -m pytest -q", out="17 passed in 2.5s\n", dur=(2000, 2800))
        self.finish_turn("Documented the retry behaviour and added the changelog entry.")

        self.turn("Make the retry count configurable from the environment and raise a clear error when we give up.")
        self.subagent(7)
        self.explore(8)
        self.edit(7); self.edit(8)
        self.bash("python -m pytest -q", fail=FAIL_TEXT[0], dur=(2000, 3000))
        self.read("src/acme/config.py"); self.edit(8)
        self.edit(9); self.edit(10); self.edit(11)
        self.bash("python -m pytest -q", fail=FAIL_TEXT[2], dur=(2000, 3000))
        self.edit(12)
        self.bash("python -m pytest -q", out="18 passed in 2.7s\n", dur=(2100, 3000))
        self.bash("ruff check src tests", out="All checks passed!\n", dur=(200, 700))
        self.finish_turn("Retry count now comes from ACME_MAX_RETRIES and exhaustion raises RetriesExhausted.")

        self.turn("Run the whole suite one more time and summarise the diff.")
        self.explore(7)
        self.bash("python -m pytest -q --cov=acme", out="18 passed, coverage 91%\n", dur=(2600, 3600))
        self.bash("git diff --stat", out=" 8 files changed, 94 insertions(+), 6 deletions(-)\n")
        self.finish_turn("All 18 tests pass; the change touches 8 files.")
        self.wait(2000, 5000)
        self.emit("SessionEnd", reason="prompt_input_exit")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--wid", required=True, help="path to the wid binary")
    ap.add_argument("--project", required=True, help="project directory (run `wid init` there first)")
    ap.add_argument("--seed", type=int, default=7)
    args = ap.parse_args()
    s = Session(os.path.abspath(args.wid), os.path.abspath(args.project), args.seed)
    s.run()
    print(f"recorded {s.n} events for session {SESSION}")


if __name__ == "__main__":
    sys.exit(main())
