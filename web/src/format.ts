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
  Bash: "var(--tool-bash)",
  Read: "var(--tool-read)",
  Edit: "var(--tool-edit)",
  MultiEdit: "var(--tool-edit)",
  Write: "var(--tool-edit)",
  Grep: "var(--tool-grep)",
  Glob: "var(--tool-grep)",
  WebFetch: "var(--tool-web)",
};

/** CSS color (a token reference) for a tool's name and heatmap cell. */
export const toolColor = (tool: string | null): string => (tool && TOOL_HUES[tool]) || "var(--tool-other)";
