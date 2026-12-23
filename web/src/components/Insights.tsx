import type { SessionStats, ToolStats } from "../api";
import { duration, toolColor } from "../format";

interface Props {
  stats: SessionStats;
  cwd: string | null;
  onOpen: (toolUseId: string) => void;
}

const byTime = (a: ToolStats, b: ToolStats) => b.total_ms - a.total_ms;
const byFailRate = (a: ToolStats, b: ToolStats) => b.fail_rate - a.fail_rate || b.failed - a.failed || b.calls - a.calls;

const R = 22;
const C = 2 * Math.PI * R;

/** Ring gauge, 3px stroke, with the failed/calls fraction in the middle. */
function Ring({ t }: { t: ToolStats }) {
  const pct = Math.round(100 * t.fail_rate);
  return (
    <div className="ring">
      <svg width="56" height="56" viewBox="0 0 56 56" role="img" aria-label={`${t.tool}: ${t.failed} of ${t.calls} calls failed, ${pct} percent`}>
        <circle cx="28" cy="28" r={R} fill="none" stroke="var(--hair-strong)" strokeWidth="3" />
        {t.failed > 0 && (
          <circle
            cx="28"
            cy="28"
            r={R}
            fill="none"
            stroke="var(--failed)"
            strokeWidth="3"
            strokeLinecap="butt"
            strokeDasharray={`${Math.max(2, C * t.fail_rate)} ${C}`}
            transform="rotate(-90 28 28)"
          />
        )}
        <text x="28" y="32" textAnchor="middle" className="ring-frac" fill={t.failed > 0 ? "var(--text)" : "var(--muted)"}>
          {t.failed}/{t.calls}
        </text>
      </svg>
      <span className="ring-name" style={{ color: toolColor(t.tool) }}>
        {t.tool}
      </span>
      <span className={t.failed > 0 ? "ring-pct failed" : "ring-pct"}>{pct}%</span>
    </div>
  );
}

export function Insights({ stats, cwd, onOpen }: Props) {
  const maxTime = Math.max(1, ...stats.tools.map((t) => t.total_ms));
  const busy = stats.tools.reduce((n, t) => n + t.total_ms, 0);
  const timed = [...stats.tools].sort(byTime);
  const failing = [...stats.tools].sort(byFailRate);
  const rel = (s: string) => (cwd && s.startsWith(`${cwd}/`) ? s.slice(cwd.length + 1) : s);

  return (
    <div className="insights">
      <div className="bento">
        <section className="cell c-time" aria-labelledby="h-time">
          <h2 id="h-time">time by tool</h2>
          <div className="bars">
            {timed.map((t) => (
              <div className="bar" key={t.tool}>
                <span style={{ color: toolColor(t.tool) }}>{t.tool}</span>
                <span className="track">
                  <span className="fill" style={{ width: `${Math.max((100 * t.total_ms) / maxTime, t.total_ms > 0 ? 1 : 0)}%`, background: toolColor(t.tool) }} />
                </span>
                <span className="val">
                  {duration(t.total_ms)}
                  <span className="share">{busy > 0 ? `${Math.round((100 * t.total_ms) / busy)}%` : "0%"}</span>
                </span>
              </div>
            ))}
          </div>
        </section>
        <section className="cell c-fail" aria-labelledby="h-fail">
          <h2 id="h-fail">failure rate</h2>
          <div className="rings">
            {failing.map((t) => (
              <Ring key={t.tool} t={t} />
            ))}
          </div>
        </section>
        <section className="cell c-slow" aria-labelledby="h-slow">
          <h2 id="h-slow">slowest actions</h2>
          <div className="tscroll">
            <table className="dense">
              <thead>
                <tr>
                  <th>Took</th>
                  <th>Tool</th>
                  <th>Input</th>
                  <th>Outcome</th>
                </tr>
              </thead>
              <tbody>
                {stats.slowest.map((a, i) => (
                  <tr key={a.tool_use_id ?? i} className={a.tool_use_id ? "go" : undefined}>
                    <td className="num">{duration(a.duration_ms)}</td>
                    <td style={{ color: toolColor(a.tool) }}>{a.tool}</td>
                    <td className="in">
                      {a.tool_use_id ? (
                        <button type="button" className="link" title={a.input} onClick={() => onOpen(a.tool_use_id!)}>
                          {rel(a.input)}
                        </button>
                      ) : (
                        rel(a.input)
                      )}
                    </td>
                    <td className={a.outcome === "failed" || a.outcome === "interrupted" ? "failed" : "muted"}>{a.outcome}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
        <section className="cell c-per" aria-labelledby="h-per">
          <h2 id="h-per">per tool</h2>
          <div className="tscroll">
            <table className="dense">
              <thead>
                <tr>
                  <th>Tool</th>
                  <th className="r">Calls</th>
                  <th className="r">Failed</th>
                  <th className="r">Median</th>
                  <th className="r">p95</th>
                  <th className="r">Total</th>
                </tr>
              </thead>
              <tbody>
                {timed.map((t) => (
                  <tr key={t.tool}>
                    <td style={{ color: toolColor(t.tool) }}>{t.tool}</td>
                    <td className="num r">{t.calls}</td>
                    <td className={`num r ${t.failed ? "failed" : "muted"}`}>{t.failed}</td>
                    <td className="num r">{duration(t.median_ms)}</td>
                    <td className="num r">{duration(t.p95_ms)}</td>
                    <td className="num r">{duration(t.total_ms)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </div>
  );
}
