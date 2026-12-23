import type { SessionStats } from "../api";
import { toolColor } from "../format";
import { summarize } from "../summary";

/** The session as one sentence with the numbers picked out. */
export function Summary({ stats }: { stats: SessionStats | null }) {
  if (!stats) return <div className="skel" style={{ width: "min(520px, 80%)", height: 28 }} aria-hidden="true" />;
  return (
    <h1 className="sentence">
      {summarize(stats).map((p, i) => (
        <span
          key={i}
          className={p.tone === "num" ? "n" : p.tone === "failed" ? "n failed" : undefined}
          style={p.tone === "tool" ? { color: toolColor(p.tool ?? null) } : undefined}
        >
          {p.text}
        </span>
      ))}
    </h1>
  );
}
