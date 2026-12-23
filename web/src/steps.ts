import type { Action, EventRow } from "./api";

/** One row of the replay: a tool call (start joined with its finish) or a plain event. */
export interface Step {
  /** Position in the ordered list of steps. */
  n: number;
  ts_ms: number;
  /** Event name used for filtering; for tool calls the event that finished it. */
  event: string;
  tool: string | null;
  action: Action | null;
  /** Index of the underlying event in the session, for payload lookups. */
  eventIndex: number;
  agent_id: string | null;
  label: string;
}

const FINISHERS = new Set(["PostToolUse", "PostToolUseFailure", "PermissionDenied"]);

const OUTCOME_EVENT: Record<string, string> = {
  ok: "PostToolUse",
  interrupted: "PostToolUseFailure",
  failed: "PostToolUseFailure",
  denied: "PermissionDenied",
  pending: "PreToolUse",
};

export function buildSteps(events: EventRow[], actions: Action[]): Step[] {
  const byId = new Map<string, Action>();
  for (const a of actions) if (a.tool_use_id) byId.set(a.tool_use_id, a);
  const started = new Set<string>();
  const steps: Step[] = [];
  for (const e of events) {
    const id = e.tool_use_id;
    const action = id ? byId.get(id) : undefined;
    if (e.event === "PreToolUse" && action && id) {
      started.add(id);
      steps.push({
        n: steps.length,
        ts_ms: e.ts_ms,
        event: OUTCOME_EVENT[action.outcome] ?? "PreToolUse",
        tool: action.tool,
        action,
        eventIndex: e.index,
        agent_id: e.agent_id,
        label: action.input,
      });
    } else if (FINISHERS.has(e.event) && id && started.has(id)) {
      continue;
    } else {
      steps.push({
        n: steps.length,
        ts_ms: e.ts_ms,
        event: e.event,
        tool: e.tool_name,
        action: FINISHERS.has(e.event) && action ? action : null,
        eventIndex: e.index,
        agent_id: e.agent_id,
        label: e.label,
      });
    }
  }
  return steps;
}

export interface Filters {
  tools: Set<string>;
  events: Set<string>;
  text: string;
}

export const emptyFilters = (): Filters => ({ tools: new Set(), events: new Set(), text: "" });

export function applyFilters(steps: Step[], f: Filters): Step[] {
  const needle = f.text.trim().toLowerCase();
  return steps.filter((s) => {
    if (f.tools.size > 0 && !(s.tool && f.tools.has(s.tool))) return false;
    if (f.events.size > 0 && !f.events.has(s.event)) return false;
    if (needle) {
      const hay = [s.event, s.tool ?? "", s.label, s.action?.result ?? ""].join(" ").toLowerCase();
      if (!hay.includes(needle)) return false;
    }
    return true;
  });
}

export const isFailure = (s: Step) =>
  s.action?.outcome === "failed" || s.action?.outcome === "interrupted";

/** Live mode: keep following the end if the cursor was on the last step. */
export function stickToEnd(cursor: number, prevTotal: number, nextTotal: number): number {
  return prevTotal > 0 && cursor >= prevTotal - 1 ? Math.max(0, nextTotal - 1) : cursor;
}
