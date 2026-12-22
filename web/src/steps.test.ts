import { describe, expect, it } from "vitest";
import type { Action, EventRow } from "./api";
import { applyFilters, buildSteps, emptyFilters, stickToEnd } from "./steps";

const ev = (index: number, event: string, extra: Partial<EventRow> = {}): EventRow => ({
  index,
  ts_ms: 1000 * index,
  event,
  tool_name: null,
  tool_use_id: null,
  agent_id: null,
  prompt_id: null,
  duration_ms: null,
  label: "",
  ...extra,
});

const action = (id: string, tool: string, outcome: Action["outcome"], input: string): Action => ({
  tool,
  tool_use_id: id,
  agent_id: null,
  start_ms: 0,
  duration_ms: 10,
  outcome,
  input,
  result: "",
});

const events = [
  ev(0, "UserPromptSubmit", { label: "fix the bug" }),
  ev(1, "PreToolUse", { tool_name: "Bash", tool_use_id: "a" }),
  ev(2, "PostToolUseFailure", { tool_name: "Bash", tool_use_id: "a" }),
  ev(3, "PreToolUse", { tool_name: "Read", tool_use_id: "b" }),
  ev(4, "PostToolUse", { tool_name: "Read", tool_use_id: "b" }),
  ev(5, "Stop"),
];
const actions = [action("a", "Bash", "failed", "cargo test"), action("b", "Read", "ok", "src/main.rs")];

describe("buildSteps", () => {
  it("joins a tool call's start and finish into one step", () => {
    const steps = buildSteps(events, actions);
    expect(steps.map((s) => s.event)).toEqual(["UserPromptSubmit", "PostToolUseFailure", "PostToolUse", "Stop"]);
    expect(steps[1]).toMatchObject({ tool: "Bash", label: "cargo test", eventIndex: 1 });
    expect(steps.map((s) => s.n)).toEqual([0, 1, 2, 3]);
  });

  it("keeps a finish event whose start was never recorded", () => {
    const steps = buildSteps([ev(0, "PostToolUse", { tool_use_id: "z", tool_name: "Read" })], []);
    expect(steps).toHaveLength(1);
  });

  it("shows a call with no finish as pending", () => {
    const steps = buildSteps([ev(0, "PreToolUse", { tool_use_id: "p", tool_name: "Bash" })], [action("p", "Bash", "pending", "sleep")]);
    expect(steps[0]).toMatchObject({ event: "PreToolUse" });
  });
});

describe("applyFilters", () => {
  const steps = buildSteps(events, actions);

  it("filters by tool, event and text", () => {
    expect(applyFilters(steps, { ...emptyFilters(), tools: new Set(["Bash"]) })).toHaveLength(1);
    expect(applyFilters(steps, { ...emptyFilters(), events: new Set(["Stop", "UserPromptSubmit"]) })).toHaveLength(2);
    expect(applyFilters(steps, { ...emptyFilters(), text: "MAIN.RS" })).toHaveLength(1);
    expect(applyFilters(steps, emptyFilters())).toHaveLength(4);
  });

  it("combines filters with AND", () => {
    const f = { ...emptyFilters(), tools: new Set(["Bash"]), text: "main" };
    expect(applyFilters(steps, f)).toHaveLength(0);
  });
});

describe("stickToEnd", () => {
  it("follows new steps only when the cursor was at the end", () => {
    expect(stickToEnd(9, 10, 14)).toBe(13);
    expect(stickToEnd(3, 10, 14)).toBe(3);
    expect(stickToEnd(0, 0, 5)).toBe(0);
  });
});
