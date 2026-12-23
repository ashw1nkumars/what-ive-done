import { describe, expect, it } from "vitest";
import type { ActionDetail } from "./api";
import { relative, resultLine } from "./resultline";

const detail = (tool: string, input: Record<string, unknown>, response: unknown, extra: Partial<ActionDetail> = {}): ActionDetail => ({
  action: { tool, tool_use_id: "t", agent_id: null, start_ms: 0, duration_ms: 1, outcome: "ok", input: "", result: "" },
  tool_input: input,
  tool_response: response,
  error: null,
  denied_reason: null,
  ...extra,
});

describe("resultLine", () => {
  it("describes writes, edits and reads", () => {
    expect(resultLine(detail("Write", { content: "a\nb\nc\n" }, { type: "create" }))).toBe("created, 3 lines");
    expect(resultLine(detail("Edit", { old_string: "a\n", new_string: "a\nb\nc\n" }, {}))).toBe("edited, +3 -1");
    expect(resultLine(detail("Read", {}, { file: { content: "1\tx\n2\ty\n" } }))).toBe("read 2 lines");
  });

  it("counts files and matches and quotes the first output line", () => {
    expect(resultLine(detail("Glob", {}, { filenames: ["a"] }))).toBe("1 file");
    expect(resultLine(detail("Grep", {}, { content: "a:1\nb:2" }))).toBe("2 matches");
    expect(resultLine(detail("Bash", {}, { stdout: "15 passed in 2.1s\nmore\n" }))).toBe("15 passed in 2.1s");
    expect(resultLine(detail("Bash", {}, { stdout: "" }))).toBe("no output");
  });

  it("prefers the failure reason", () => {
    expect(resultLine(detail("Edit", {}, null, { error: "String to replace not found.\nmore" }))).toBe("String to replace not found.");
  });
});

describe("relative", () => {
  it("strips the project directory", () => {
    expect(relative("/work/acme/src/a.py", "/work/acme")).toBe("src/a.py");
    expect(relative("git status", "/work/acme")).toBe("git status");
    expect(relative("/x/y", null)).toBe("/x/y");
  });
});
