import { useEffect, useMemo, useRef, useState } from "react";
import { duration, elapsed, toolColor } from "../format";
import { CELL, GAP, layoutHeat, PITCH, type HeatCell } from "../heat";
import { isFailure, type Step } from "../steps";

const PAD_X = 8;
const PAD_Y = 3;
const HEIGHT = 64;
const MIN_COLS = 60;

interface Props {
  steps: Step[];
  cursor: number;
  start: number;
  onSeek: (n: number) => void;
}

const cellX = (col: number) => PAD_X + col * PITCH;
const cellY = (row: number) => HEIGHT - PAD_Y - CELL - row * PITCH;

/** Activity band: one 8px cell per action, stacked upward inside its time bucket. */
export function Heatband({ steps, cursor, start, onSeek }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [hover, setHover] = useState<{ cell: HeatCell; x: number } | null>(null);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  const want = Math.max(MIN_COLS, Math.floor((width - PAD_X * 2) / PITCH));
  const layout = useMemo(() => layoutHeat(steps, want), [steps, want]);
  const byCol = useMemo(() => {
    const m = new Map<number, HeatCell[]>();
    for (const c of layout.cells) m.set(c.col, [...(m.get(c.col) ?? []), c]);
    return m;
  }, [layout]);
  const svgWidth = PAD_X * 2 + layout.cols * PITCH - GAP;
  const playX = cellX(layout.stepCol[Math.min(cursor, steps.length - 1)] ?? 0) + CELL / 2;

  /** The cell nearest a pointer position: same column first, then the closest column with cells. */
  const pick = (clientX: number, clientY: number): HeatCell | null => {
    const r = box.current?.getBoundingClientRect();
    if (!r || layout.cells.length === 0) return null;
    const x = clientX - r.left + (box.current?.scrollLeft ?? 0);
    const col = Math.round((x - PAD_X - CELL / 2) / PITCH);
    const row = Math.round((HEIGHT - PAD_Y - CELL / 2 - (clientY - r.top)) / PITCH - 0.5);
    for (let d = 0; d < layout.cols; d++) {
      for (const c of [col - d, col + d]) {
        const here = byCol.get(c);
        if (here) return [...here].sort((a, b) => Math.abs(a.row - row) - Math.abs(b.row - row))[0] ?? null;
      }
    }
    return null;
  };

  // On narrow screens the band scrolls inside itself; keep the playhead in view.
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    if (playX < el.scrollLeft + 24 || playX > el.scrollLeft + el.clientWidth - 24) {
      el.scrollLeft = Math.max(0, playX - el.clientWidth / 2);
    }
  }, [playX]);

  const seekTo = (cell: HeatCell | null) => cell && onSeek(cell.step);
  const tip = hover ? steps[hover.cell.step] : null;

  return (
    <div className="band">
      <div
        ref={box}
        className="band-scroll"
        role="slider"
        tabIndex={0}
        aria-label="Replay position, activity heatmap"
        aria-valuemin={1}
        aria-valuemax={Math.max(1, steps.length)}
        aria-valuenow={cursor + 1}
        onPointerDown={(e) => {
          if (e.pointerType === "mouse") e.currentTarget.setPointerCapture(e.pointerId);
          seekTo(pick(e.clientX, e.clientY));
        }}
        onPointerMove={(e) => {
          const cell = pick(e.clientX, e.clientY);
          if (e.pointerType === "mouse" && e.buttons === 1) seekTo(cell);
          setHover(cell ? { cell, x: cellX(cell.col) - e.currentTarget.scrollLeft } : null);
        }}
        onPointerLeave={() => setHover(null)}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") onSeek(cursor + 1);
          else if (e.key === "ArrowLeft") onSeek(cursor - 1);
          else if (e.key === "Home") onSeek(0);
          else if (e.key === "End") onSeek(steps.length - 1);
          else return;
          e.preventDefault();
        }}
      >
        {steps.length === 0 ? (
          <div className="band-empty">No actions to plot.</div>
        ) : (
          <svg width={svgWidth} height={HEIGHT} aria-hidden="true">
            {layout.cells.map((c) => {
              const s = steps[c.step]!;
              const bad = isFailure(s) || s.action?.outcome === "denied";
              const color = bad ? (s.action?.outcome === "denied" ? "var(--interrupted)" : "var(--failed)") : toolColor(s.tool);
              return (
                <rect
                  key={c.step}
                  x={cellX(c.col) + (bad ? 0.5 : 0)}
                  y={cellY(c.row) + (bad ? 0.5 : 0)}
                  width={bad ? CELL - 1 : CELL}
                  height={bad ? CELL - 1 : CELL}
                  rx={1}
                  fill={color}
                  stroke={bad || hover?.cell.step === c.step ? "var(--text)" : "none"}
                  strokeWidth={bad || hover?.cell.step === c.step ? 1 : 0}
                  opacity={c.step > cursor ? 0.45 : 1}
                />
              );
            })}
            <line x1={playX} x2={playX} y1={0} y2={HEIGHT} stroke="var(--accent)" strokeWidth={1.5} />
          </svg>
        )}
      </div>
      {hover && tip?.action && (
        <div className="tip" role="presentation" style={{ left: Math.min(Math.max(hover.x, 8), Math.max(8, width - 190)) }}>
          <span style={{ color: toolColor(tip.tool) }}>{tip.tool}</span>
          <span>{elapsed(tip.ts_ms - start)}</span>
          <span>{duration(tip.action.duration_ms)}</span>
        </div>
      )}
    </div>
  );
}
