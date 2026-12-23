import type { SessionStats } from "./api";

/** One run of the summary sentence; `tone` marks the numbers and the tool that get a color. */
export interface Part {
  text: string;
  tone?: "num" | "failed" | "tool";
  tool?: string;
}

/** The session length split into the number and its unit word ("8", " minutes"). */
export function spanWords(ms: number): { num: string; unit: string } {
  const s = Math.round(ms / 1000);
  if (s < 60) return { num: String(s), unit: s === 1 ? " second" : " seconds" };
  const m = Math.round(s / 60);
  if (m < 60) return { num: String(m), unit: m === 1 ? " minute" : " minutes" };
  const rest = m % 60;
  return { num: rest === 0 ? `${Math.floor(m / 60)}h` : `${Math.floor(m / 60)}h ${rest}m`, unit: "" };
}

/** "8 minutes. 105 tool calls, 7 failed. Mostly Bash." built from the stats. */
export function summarize(stats: SessionStats): Part[] {
  const { num, unit } = spanWords(stats.span_ms);
  const parts: Part[] = [{ text: num, tone: "num" }, { text: `${unit}. ` }];
  const calls = stats.tools.reduce((n, t) => n + t.calls, 0);
  const failed = stats.tools.reduce((n, t) => n + t.failed, 0);
  if (calls === 0) return [...parts, { text: "No tool calls yet." }];
  parts.push({ text: String(calls), tone: "num" }, { text: calls === 1 ? " tool call" : " tool calls" });
  if (failed > 0) parts.push({ text: ", " }, { text: String(failed), tone: "failed" }, { text: " failed. " });
  else parts.push({ text: ", none failed. " });
  // Mostly: the tool the session spent its time in; call count breaks ties.
  const top = [...stats.tools].sort((a, b) => b.total_ms - a.total_ms || b.calls - a.calls || a.tool.localeCompare(b.tool))[0];
  if (top) parts.push({ text: "Mostly " }, { text: top.tool, tone: "tool", tool: top.tool }, { text: "." });
  return parts;
}

export const summaryText = (parts: Part[]): string => parts.map((p) => p.text).join("");
