import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { fetchActionDetail } from "../api";
import { duration, elapsed, toolColor } from "../format";
import { relative, resultLine } from "../resultline";
import type { Step } from "../steps";
import { offsets, windowRange } from "../windowing";
import { Icon } from "./Icon";

export const TOOL_ROW = 48;
export const NOTE_ROW = 32;

const EVENT_NAMES: Record<string, string> = {
  UserPromptSubmit: "Prompt",
  Stop: "Stop",
  StopFailure: "Stop failed",
  PermissionRequest: "Permission requested",
  PermissionDenied: "Permission denied",
  Notification: "Notification",
  SessionStart: "Session start",
  SessionEnd: "Session end",
  SubagentStart: "Subagent start",
  SubagentStop: "Subagent stop",
  InstructionsLoaded: "Instructions loaded",
  PreCompact: "Compacting",
  PostCompact: "Compacted",
};

interface Props {
  session: string;
  steps: Step[];
  cursor: number;
  start: number;
  cwd: string | null;
  onSelect: (i: number) => void;
}

const BAD = new Set(["failed", "interrupted", "denied"]);

export function Transcript({ session, steps, cursor, start, cwd, onSelect }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(480);
  const [lines, setLines] = useState<Record<string, string | null>>({});
  const asked = useRef(new Set<string>());

  const offs = useMemo(() => offsets(steps.map((s) => (s.action ? TOOL_ROW : NOTE_ROW))), [steps]);
  const [from, to] = windowRange(offs, scrollTop, height);

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);

  // Keep the selected row in view without animating, so playback never lags behind.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || cursor < 0 || cursor >= steps.length) return;
    const top = offs[cursor]!;
    const bottom = offs[cursor + 1]!;
    // Rows near an edge are not enough context: when the selection leaves the comfortable
    // middle, re-center it instead of nudging by one row.
    const margin = TOOL_ROW * 2;
    if (top < el.scrollTop + margin || bottom > el.scrollTop + el.clientHeight - margin) {
      el.scrollTop = Math.max(0, top - (el.clientHeight - (bottom - top)) * 0.4);
    }
  }, [cursor, offs, steps.length]);

  // One-line results come from the call detail; fetched for the rows on screen only.
  useEffect(() => {
    const t = setTimeout(() => {
      for (const s of steps.slice(from, to)) {
        const id = s.action?.tool_use_id;
        if (!s.action || !id || BAD.has(s.action.outcome) || s.action.outcome === "pending") continue;
        const key = `${id}:${s.action.outcome}`;
        if (asked.current.has(key)) continue;
        asked.current.add(key);
        fetchActionDetail(session, id).then(
          (d) => setLines((prev) => ({ ...prev, [key]: resultLine(d) })),
          () => asked.current.delete(key),
        );
      }
    }, 60);
    return () => clearTimeout(t);
  }, [steps, from, to, session]);

  const rows = [];
  for (let i = from; i < to; i++) {
    const s = steps[i]!;
    const top = offs[i]!;
    const cls = `row ${i === cursor ? "cursor" : ""} ${i > cursor ? "future" : ""}`;
    const t = elapsed(s.ts_ms - start);
    const a = s.action;
    if (!a) {
      rows.push(
        <div key={s.n} role="option" aria-selected={i === cursor} className={`${cls} note`} style={{ top, height: NOTE_ROW }} onClick={() => onSelect(i)}>
          <span className="t">{t}</span>
          <span className="note-text">
            <span className="note-kind">{EVENT_NAMES[s.event] ?? s.event}</span>
            {s.label && <span className="note-label">{s.label}</span>}
          </span>
        </div>,
      );
      continue;
    }
    const bad = BAD.has(a.outcome);
    const second = bad ? a.result : (lines[`${a.tool_use_id}:${a.outcome}`] ?? null);
    const args = relative(s.label, cwd);
    rows.push(
      <div key={s.n} role="option" aria-selected={i === cursor} className={`${cls} ${bad ? `bad ${a.outcome}` : ""} ${s.agent_id ? "sub" : ""}`} style={{ top, height: TOOL_ROW }} onClick={() => onSelect(i)}>
        <div className="line1">
          <span className="t">{t}</span>
          <span className="call" title={`${a.tool}(${s.label})`}>
            <span className="name" style={{ color: toolColor(a.tool) }}>
              {a.tool}
            </span>
            <span className="args">({args})</span>
          </span>
          <span className="dur">{a.outcome === "denied" ? "denied" : duration(a.duration_ms)}</span>
        </div>
        <div className="line2">
          <span className="elbow" aria-hidden="true">
            {"\u2514"}
          </span>
          {bad && <Icon name="cross" size={12} />}
          <span className={`res ${second === null ? "wait" : ""}`}>{second ?? " "}</span>
        </div>
      </div>,
    );
  }

  return (
    <div ref={box} className="transcript" role="listbox" aria-label="Steps" onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}>
      {steps.length === 0 && <div className="empty-note">No steps match the filters.</div>}
      <div className="spacer" style={{ height: offs[offs.length - 1] }}>
        {rows}
      </div>
    </div>
  );
}

export function TranscriptSkeleton() {
  return (
    <div className="transcript" aria-busy="true" aria-label="Loading steps">
      {Array.from({ length: 9 }, (_, i) => (
        <div key={i} className="row skel-row">
          <div className="skel" style={{ width: `${34 + ((i * 17) % 40)}%`, height: 12 }} />
          <div className="skel" style={{ width: `${20 + ((i * 29) % 36)}%`, height: 10, marginTop: 8, marginLeft: 24 }} />
        </div>
      ))}
    </div>
  );
}
