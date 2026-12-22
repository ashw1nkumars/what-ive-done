import { useRef } from "react";
import { toolColor } from "../format";
import { isFailure, type Step } from "../steps";

interface Props {
  steps: Step[];
  cursor: number;
  onSeek: (n: number) => void;
}

/** One bar per step; the scrubber. Click or drag to seek, arrow keys to step. */
export function Strip({ steps, cursor, onSeek }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const n = Math.max(1, steps.length);

  const seekFromPointer = (clientX: number) => {
    const box = ref.current?.getBoundingClientRect();
    if (!box || box.width === 0) return;
    onSeek(Math.floor(((clientX - box.left) / box.width) * n));
  };

  return (
    <div
      ref={ref}
      className="strip"
      role="slider"
      tabIndex={0}
      aria-label="Replay position"
      aria-valuemin={1}
      aria-valuemax={steps.length}
      aria-valuenow={cursor + 1}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        seekFromPointer(e.clientX);
      }}
      onPointerMove={(e) => e.buttons === 1 && seekFromPointer(e.clientX)}
      onKeyDown={(e) => {
        if (e.key === "ArrowRight") onSeek(cursor + 1);
        else if (e.key === "ArrowLeft") onSeek(cursor - 1);
        else if (e.key === "Home") onSeek(0);
        else if (e.key === "End") onSeek(steps.length - 1);
        else return;
        e.preventDefault();
      }}
    >
      <svg viewBox={`0 0 ${n} 100`} preserveAspectRatio="none" aria-hidden="true">
        {steps.map((s, i) => {
          const failed = isFailure(s);
          const isTool = s.action !== null;
          const h = failed ? 86 : isTool ? 52 : 22;
          const fill = failed ? "var(--red)" : isTool ? toolColor(s.tool) : "var(--faint)";
          return (
            <rect
              key={s.n}
              x={i + 0.12}
              y={(100 - h) / 2}
              width={0.76}
              height={h}
              fill={fill}
              opacity={i <= cursor ? 1 : 0.4}
            />
          );
        })}
        <rect x={cursor} y={0} width={Math.max(0.35, n / 400)} height={100} fill="var(--accent)" />
      </svg>
    </div>
  );
}
