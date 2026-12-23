import { useEffect, useMemo, useRef, useState } from "react";
import { elapsed, duration, toolColor } from "../format";
import { SPEEDS, usePlayback } from "../playback";
import { applyFilters, emptyFilters, isFailure, stickToEnd, type Filters, type Step } from "../steps";
import { Detail } from "./Detail";
import { Strip } from "./Strip";

interface Props {
  session: string;
  steps: Step[];
  start: number;
  /** Follow the end of a session that is still being recorded. */
  live: boolean;
  /** Ask the replay to jump to a tool call; `n` makes repeat requests distinct. */
  focus: { id: string; n: number } | null;
}

function toggled(set: Set<string>, v: string): Set<string> {
  const next = new Set(set);
  if (!next.delete(v)) next.add(v);
  return next;
}

export function Replay({ session, steps, start, live, focus }: Props) {
  const [filters, setFilters] = useState<Filters>(emptyFilters);
  const visible = useMemo(() => applyFilters(steps, filters), [steps, filters]);
  const times = useMemo(() => visible.map((s) => s.ts_ms), [visible]);
  const pb = usePlayback(times);
  const cursorRow = useRef<HTMLDivElement>(null);

  // Derived-state pattern: react to a new focus request while rendering.
  const [seenFocus, setSeenFocus] = useState<number | null>(null);
  if (focus && focus.n !== seenFocus) {
    setSeenFocus(focus.n);
    setFilters(emptyFilters());
    const at = steps.findIndex((s) => s.action?.tool_use_id === focus.id);
    if (at >= 0) pb.jump(at);
  }

  // Live mode: stay on the newest step unless the user moved away from it.
  const [seenTotal, setSeenTotal] = useState(visible.length);
  if (visible.length !== seenTotal) {
    setSeenTotal(visible.length);
    if (live) pb.jump(stickToEnd(pb.cursor, seenTotal, visible.length));
  }

  const tools = useMemo(() => [...new Set(steps.flatMap((s) => (s.tool && s.action ? [s.tool] : [])))].sort(), [steps]);
  const events = useMemo(() => [...new Set(steps.map((s) => s.event))].sort(), [steps]);
  const current = visible[Math.min(pb.cursor, visible.length - 1)] ?? null;
  const total = visible.length;

  useEffect(() => {
    cursorRow.current?.scrollIntoView({ block: "nearest" });
  }, [pb.cursor, total]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.tagName === "INPUT" || t.tagName === "SELECT" || t.getAttribute("role") === "slider") return;
      if (e.key === " ") pb.toggle();
      else if (e.key === "ArrowRight") pb.step(1);
      else if (e.key === "ArrowLeft") pb.step(-1);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pb]);

  const rel = (s: Step) => elapsed(s.ts_ms - start);

  return (
    <>
      <div className="controls">
        <div className="transport">
          <button onClick={() => pb.step(-1)} disabled={pb.cursor <= 0} aria-label="Step back" title="Step back (left arrow)">
            Back
          </button>
          <button className={pb.playing ? "on" : ""} onClick={pb.toggle} disabled={total === 0} aria-label={pb.playing ? "Pause" : "Play"} title="Play or pause (space)">
            {pb.playing ? "Pause" : "Play"}
          </button>
          <button onClick={() => pb.step(1)} disabled={pb.cursor >= total - 1} aria-label="Step forward" title="Step forward (right arrow)">
            Step
          </button>
          <select value={pb.speed} onChange={(e) => pb.setSpeed(Number(e.target.value))} aria-label="Speed">
            {SPEEDS.map((s) => (
              <option key={s} value={s}>
                {s}x
              </option>
            ))}
          </select>
          <span className="time">
            {total === 0 ? "no steps" : `${pb.cursor + 1} / ${total}  ·  ${current ? rel(current) : ""}`}
          </span>
        </div>
        <Strip steps={visible} cursor={pb.cursor} onSeek={pb.seek} />
        <div className="filters">
          <input
            type="search"
            placeholder="Search steps"
            aria-label="Search steps"
            value={filters.text}
            onChange={(e) => setFilters({ ...filters, text: e.target.value })}
          />
          <span className="flabel">Tool</span>
          {tools.map((t) => (
            <button
              key={t}
              className={`chip ${filters.tools.has(t) ? "on" : ""}`}
              style={{ borderLeft: `3px solid ${toolColor(t)}` }}
              onClick={() => setFilters({ ...filters, tools: toggled(filters.tools, t) })}
            >
              {t}
            </button>
          ))}
          <span className="flabel">Event</span>
          {events.map((ev) => (
            <button
              key={ev}
              className={`chip ${filters.events.has(ev) ? "on" : ""}`}
              onClick={() => setFilters({ ...filters, events: toggled(filters.events, ev) })}
            >
              {ev}
            </button>
          ))}
        </div>
      </div>
      <div className="work">
        <div className="steps" role="listbox" aria-label="Steps">
          {total === 0 && <div className="empty">No steps match the filters.</div>}
          {visible.map((s, i) => (
            <div
              key={s.n}
              ref={i === pb.cursor ? cursorRow : undefined}
              role="option"
              aria-selected={i === pb.cursor}
              className={`step ${i === pb.cursor ? "cursor" : ""} ${i > pb.cursor ? "future" : ""}`}
              onClick={() => pb.seek(i)}
            >
              <span className="t">{rel(s)}</span>
              <span className={`tool ${s.action ? "" : "ev"}`} style={s.action ? { color: toolColor(s.tool) } : undefined}>
                {s.action ? s.tool : s.event}
              </span>
              <span className="lab">
                <span className={s.action ? `out-${s.action.outcome}` : undefined}>
                  {s.agent_id && <span className="sub">{"> "}</span>}
                  {s.label}
                </span>
                {s.action && (
                  <span className="dur">
                    {isFailure(s) ? "failed " : s.action.outcome === "denied" ? "denied " : ""}
                    {duration(s.action.duration_ms)}
                  </span>
                )}
              </span>
            </div>
          ))}
        </div>
        <Detail session={session} step={current} />
      </div>
    </>
  );
}
