export type Outcome = "ok" | "failed" | "interrupted" | "denied" | "pending";

export interface SessionSummary {
  id: string;
  first_ms: number;
  last_ms: number;
  events: number;
  tool_calls: number;
  failed: number;
  first_prompt: string | null;
  cwd: string | null;
}

export interface EventRow {
  index: number;
  ts_ms: number;
  event: string;
  tool_name: string | null;
  tool_use_id: string | null;
  agent_id: string | null;
  prompt_id: string | null;
  duration_ms: number | null;
  label: string;
  payload?: Record<string, unknown>;
}

export interface Action {
  tool: string;
  tool_use_id: string | null;
  agent_id: string | null;
  start_ms: number;
  duration_ms: number | null;
  outcome: Outcome;
  input: string;
  result: string;
}

export interface ActionDetail {
  action: Action;
  tool_input: Record<string, unknown> | null;
  tool_response: unknown;
  error: string | null;
  denied_reason: string | null;
}

export interface ToolStats {
  tool: string;
  calls: number;
  failed: number;
  fail_rate: number;
  total_ms: number;
  median_ms: number | null;
  p95_ms: number | null;
}

export interface SessionStats {
  session: string;
  events: number;
  actions: number;
  span_ms: number;
  tools: ToolStats[];
  slowest: Action[];
}

async function getJson<T>(path: string): Promise<T> {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`${path}: ${res.status}`);
  return (await res.json()) as T;
}

const enc = encodeURIComponent;

export const fetchSessions = async () =>
  (await getJson<{ sessions: SessionSummary[] }>("/api/sessions")).sessions;

const PAGE = 1000;

/** Events from `offset` on, following pages until the end. */
export async function fetchEvents(id: string, offset = 0): Promise<EventRow[]> {
  const all: EventRow[] = [];
  for (;;) {
    const page = await getJson<{ total: number; events: EventRow[] }>(
      `/api/sessions/${enc(id)}/events?limit=${PAGE}&offset=${offset + all.length}`,
    );
    all.push(...page.events);
    if (page.events.length === 0 || offset + all.length >= page.total) return all;
  }
}

export const fetchActions = async (id: string) =>
  (await getJson<{ actions: Action[] }>(`/api/sessions/${enc(id)}/actions`)).actions;

export const fetchActionDetail = (id: string, toolUseId: string) =>
  getJson<ActionDetail>(`/api/sessions/${enc(id)}/actions/${enc(toolUseId)}`);

export const fetchEventPayload = async (id: string, index: number) =>
  (
    await getJson<{ events: EventRow[] }>(
      `/api/sessions/${enc(id)}/events?offset=${index}&limit=1&payload=1`,
    )
  ).events[0]?.payload ?? null;

export const fetchStats = (id: string) => getJson<SessionStats>(`/api/sessions/${enc(id)}/stats`);
