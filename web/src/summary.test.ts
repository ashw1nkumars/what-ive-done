import { describe, expect, it } from "vitest";
import type { SessionStats, ToolStats } from "./api";
import { spanWords, summarize, summaryText } from "./summary";

const tool = (name: string, calls: number, failed: number, total_ms = calls): ToolStats => ({
  tool: name,
  calls,
  failed,
  fail_rate: calls ? failed / calls : 0,
  total_ms,
  median_ms: null,
  p95_ms: null,
});
const stats = (span_ms: number, tools: ToolStats[]): SessionStats => ({
  session: "s",
  events: 0,
  actions: 0,
  span_ms,
  tools,
  slowest: [],
});

describe("summary sentence", () => {
  it("reads like the brief", () => {
    const s = summaryText(summarize(stats(8 * 60_000, [tool("Bash", 40, 7, 90_000), tool("Read", 40, 0, 2_000), tool("Edit", 25, 0)])));
    expect(s).toBe("8 minutes. 105 tool calls, 7 failed. Mostly Bash.");
  });

  it("names the tool with the most time, not the most calls", () => {
    const s = summaryText(summarize(stats(60_000, [tool("Read", 90, 0, 1_000), tool("Bash", 5, 0, 40_000)])));
    expect(s.endsWith("Mostly Bash.")).toBe(true);
  });

  it("marks the numbers", () => {
    const parts = summarize(stats(60_000, [tool("Read", 1, 1)]));
    expect(parts.filter((p) => p.tone).map((p) => p.tone)).toEqual(["num", "num", "failed", "tool"]);
  });

  it("handles no failures and no calls", () => {
    expect(summaryText(summarize(stats(30_000, [tool("Grep", 2, 0)])))).toBe(
      "30 seconds. 2 tool calls, none failed. Mostly Grep.",
    );
    expect(summaryText(summarize(stats(0, [])))).toBe("0 seconds. No tool calls yet.");
  });

  it("switches to hours", () => {
    expect(spanWords(72 * 60_000)).toEqual({ num: "1h 12m", unit: "" });
    expect(spanWords(60_000)).toEqual({ num: "1", unit: " minute" });
  });
});
