import type { SessionStats, ToolStats } from "../api";
import { duration, elapsed, toolColor } from "../format";

interface Props {
  stats: SessionStats;
  onOpen: (toolUseId: string) => void;
}

function Bars({ rows }: { rows: { key: string; share: number; color: string; value: string }[] }) {
  return (
    <div className="bars">
      {rows.map((r) => (
        <div className="bar" key={r.key}>
          <span>{r.key}</span>
          <span className="track">
            <span className="fill" style={{ width: `${Math.max(r.share, r.share > 0 ? 1.5 : 0)}%`, background: r.color }} />
          </span>
          <span className="val">{r.value}</span>
        </div>
      ))}
    </div>
  );
}

const byTime = (a: ToolStats, b: ToolStats) => b.total_ms - a.total_ms;
const byFailRate = (a: ToolStats, b: ToolStats) => b.fail_rate - a.fail_rate || b.failed - a.failed;

export function Insights({ stats, onOpen }: Props) {
  const failed = stats.tools.reduce((n, t) => n + t.failed, 0);
  const busy = stats.tools.reduce((n, t) => n + t.total_ms, 0);
  const maxTime = Math.max(1, ...stats.tools.map((t) => t.total_ms));
  const timed = [...stats.tools].sort(byTime);
  const failing = [...stats.tools].sort(byFailRate);
  const maxRate = Math.max(0.1, ...stats.tools.map((t) => t.fail_rate));

  return (
    <div className="insights">
      <div className="cards">
        <div className="card"><div className="v">{stats.events}</div><div className="k">events</div></div>
        <div className="card"><div className="v">{stats.actions}</div><div className="k">tool calls</div></div>
        <div className="card"><div className={`v ${failed ? "bad" : ""}`}>{failed}</div><div className="k">failed or interrupted</div></div>
        <div className="card"><div className="v">{elapsed(stats.span_ms)}</div><div className="k">session length</div></div>
        <div className="card"><div className="v">{duration(busy)}</div><div className="k">time inside tools</div></div>
      </div>
      <div className="grid2">
        <section>
          <h2>Time by tool</h2>
          <Bars
            rows={timed.map((t) => ({
              key: t.tool,
              share: (100 * t.total_ms) / maxTime,
              color: toolColor(t.tool),
              value: duration(t.total_ms),
            }))}
          />
        </section>
        <section>
          <h2>Failure rate by tool</h2>
          <Bars
            rows={failing.map((t) => ({
              key: t.tool,
              share: (100 * t.fail_rate) / maxRate,
              color: "var(--red)",
              value: `${t.failed}/${t.calls}  ${(100 * t.fail_rate).toFixed(0)}%`,
            }))}
          />
        </section>
      </div>
      <section>
        <h2>Slowest actions</h2>
        <table className="slow">
          <thead>
            <tr><th>Took</th><th>Tool</th><th>Input</th><th>Outcome</th></tr>
          </thead>
          <tbody>
            {stats.slowest.map((a, i) => (
              <tr
                key={a.tool_use_id ?? i}
                className={a.tool_use_id ? "go" : undefined}
                onClick={() => a.tool_use_id && onOpen(a.tool_use_id)}
              >
                <td className="mono">{duration(a.duration_ms)}</td>
                <td style={{ color: toolColor(a.tool) }}>{a.tool}</td>
                <td className="in" title={a.input}>{a.input}</td>
                <td className={a.outcome === "failed" || a.outcome === "interrupted" ? "bad" : "muted"}>{a.outcome}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <section style={{ marginTop: 26 }}>
        <h2>Per tool</h2>
        <table className="slow narrow">
          <thead>
            <tr><th>Tool</th><th>Calls</th><th>Failed</th><th>Median</th><th>p95</th><th>Total</th></tr>
          </thead>
          <tbody>
            {timed.map((t) => (
              <tr key={t.tool}>
                <td style={{ color: toolColor(t.tool) }}>{t.tool}</td>
                <td className="mono">{t.calls}</td>
                <td className={`mono ${t.failed ? "bad" : "muted"}`}>{t.failed}</td>
                <td className="mono">{duration(t.median_ms)}</td>
                <td className="mono">{duration(t.p95_ms)}</td>
                <td className="mono">{duration(t.total_ms)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
