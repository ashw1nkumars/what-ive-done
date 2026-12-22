export function clock(ms: number): string {
  return new Date(ms).toISOString().slice(11, 19);
}

export function dateTime(ms: number): string {
  return new Date(ms).toISOString().slice(0, 16).replace("T", " ");
}

/** Elapsed time as m:ss or h:mm:ss. */
export function elapsed(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export function duration(ms: number | null): string {
  if (ms === null) return "-";
  if (ms < 1000) return `${ms}ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)}s`;
  return `${Math.floor(ms / 60_000)}m${String(Math.floor((ms % 60_000) / 1000)).padStart(2, "0")}s`;
}

const TOOL_HUES: Record<string, string> = {
  Read: "#7a9cc6",
  Grep: "#5fb3a8",
  Glob: "#5fb3a8",
  Bash: "#d3a14a",
  Edit: "#a98bd6",
  MultiEdit: "#a98bd6",
  Write: "#a98bd6",
  WebFetch: "#6fb0d6",
  WebSearch: "#6fb0d6",
  Task: "#6fb0d6",
  Agent: "#6fb0d6",
};

export const toolColor = (tool: string | null): string => (tool && TOOL_HUES[tool]) || "#7d8596";
