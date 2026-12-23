import { useEffect, useMemo, useRef, useState } from "react";
import { elapsed, toolColor } from "../format";
import { SPEEDS, usePlayback } from "../playback";
import { applyFilters, emptyFilters, stickToEnd, type Filters, type Step } from "../steps";
import { Detail } from "./Detail";
import { EventsMenu } from "./EventsMenu";
import { Heatband } from "./Heatband";
import { Icon } from "./Icon";
import { Transcript } from "./Transcript";

interface Props {
  session: string;
  steps: Step[];
  start: number;
  cwd: string | null;
  /** Follow the end of a session that is still being recorded. */
  live: boolean;
  /** False while another view is on screen, so keys do not act on a hidden replay. */
  active: boolean;
  /** Ask the replay to jump to a tool call; `n` makes repeat requests distinct. */
  focus: { id: string; n: number } | null;
}

function toggled(set: Set<string>, v: string): Set<string> {
  const next = new Set(set);
  if (!next.delete(v)) next.add(v);
  return next;
}

export function Replay({ session, steps, start, cwd, live, active, focus }: Props) {
  const [filters, setFilters] = useState<Filters>(emptyFilters);
  const visible = useMemo(() => applyFilters(steps, filters), [steps, filters]);
  const times = useMemo(() => visible.map((s) => s.ts_ms), [visible]);
  const pb = usePlayback(times);
  const search = useRef<HTMLInputElement>(null);
  const closeSheet = useRef<HTMLButtonElement>(null);
  const [sheet, setSheet] = useState(false);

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

  const toolCounts = useMemo(() => {
    const m = new Map<string, number>();
    for (const s of steps) if (s.tool && s.action) m.set(s.tool, (m.get(s.tool) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  }, [steps]);
  const events = useMemo(() => [...new Set(steps.map((s) => s.event))].sort(), [steps]);
  const total = visible.length;
  const index = Math.min(pb.cursor, total - 1);
  const current = visible[index] ?? null;

  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const t = e.target as HTMLElement;
      const typing = t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA";
      if (typing) return;
      if (e.key === "/") search.current?.focus();
      else if (e.key === " " && t.tagName !== "BUTTON" && t.getAttribute("role") !== "tab") pb.toggle();
      else if (e.key === "j" || e.key === "J" || (e.key === "ArrowRight" && t.getAttribute("role") !== "slider")) pb.step(1);
      else if (e.key === "k" || e.key === "K" || (e.key === "ArrowLeft" && t.getAttribute("role") !== "slider")) pb.step(-1);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pb, active]);

  useEffect(() => {
    if (sheet && window.matchMedia("(max-width: 900px)").matches) closeSheet.current?.focus();
  }, [sheet]);

  const clear = () => setFilters({ ...filters, events: new Set() });

  return (
    <div className="replay">
      <Heatband steps={visible} cursor={index} start={start} onSeek={pb.seek} />
      <div className="transport">
        <div className="tbtns">
          <button type="button" className="icon-btn" onClick={() => pb.step(-1)} disabled={pb.cursor <= 0} aria-label="Step back" title="Step back (K)">
            <Icon name="back" />
          </button>
          <button
            type="button"
            className={`icon-btn ${pb.playing ? "on" : ""}`}
            onClick={pb.toggle}
            disabled={total === 0}
            aria-label={pb.playing ? "Pause" : "Play"}
            aria-pressed={pb.playing}
            title="Play or pause (Space)"
          >
            <Icon name={pb.playing ? "pause" : "play"} />
          </button>
          <button type="button" className="icon-btn" onClick={() => pb.step(1)} disabled={pb.cursor >= total - 1} aria-label="Step forward" title="Step forward (J)">
            <Icon name="step" />
          </button>
          <select value={pb.speed} onChange={(e) => pb.setSpeed(Number(e.target.value))} aria-label="Speed">
            {SPEEDS.map((s) => (
              <option key={s} value={s}>
                {s}x
              </option>
            ))}
          </select>
        </div>
        <span className="pos" aria-live="off">
          {total === 0 ? "no steps" : `${index + 1} / ${total}`}
          {current && <span className="at">{elapsed(current.ts_ms - start)}</span>}
        </span>
        <label className="search">
          <Icon name="search" size={14} />
          <input
            ref={search}
            type="search"
            placeholder="Search"
            aria-label="Search steps"
            value={filters.text}
            onChange={(e) => setFilters({ ...filters, text: e.target.value })}
            onKeyDown={(e) => e.key === "Escape" && e.currentTarget.blur()}
          />
          <kbd aria-hidden="true">/</kbd>
        </label>
      </div>
      <div className="work">
        <section className="tcol" aria-label="Transcript">
          <div className="filters">
            <div className="chips">
            {toolCounts.map(([t, n]) => (
              <button
                key={t}
                type="button"
                className={`chip ${filters.tools.has(t) ? "on" : ""}`}
                aria-pressed={filters.tools.has(t)}
                onClick={() => setFilters({ ...filters, tools: toggled(filters.tools, t) })}
              >
                <span style={{ color: toolColor(t) }}>{t}</span>
                <span className="count">{n}</span>
              </button>
            ))}
            </div>
            <EventsMenu
              events={events}
              selected={filters.events}
              onToggle={(ev) => setFilters({ ...filters, events: toggled(filters.events, ev) })}
              onClear={clear}
            />
          </div>
          <Transcript
            session={session}
            steps={visible}
            cursor={index}
            start={start}
            cwd={cwd}
            onSelect={(i) => {
              pb.seek(i);
              setSheet(true);
            }}
          />
        </section>
        <section className={`dcol ${sheet ? "open" : ""}`} aria-label="Step detail">
          <div className="sheet-bar">
            <button ref={closeSheet} type="button" className="icon-btn" aria-label="Close detail" onClick={() => setSheet(false)}>
              <Icon name="close" />
            </button>
            <span className="muted">Detail</span>
          </div>
          <Detail session={session} step={current} cwd={cwd} />
        </section>
      </div>
    </div>
  );
}
