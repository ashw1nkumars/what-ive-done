import type { Step } from "./steps";

export const CELL = 8;
export const GAP = 2;
export const PITCH = CELL + GAP;
export const ROWS = 6;

export interface HeatCell {
  /** Index into the visible steps. */
  step: number;
  col: number;
  /** 0 is the bottom row; cells stack upward. */
  row: number;
}

export interface HeatLayout {
  cells: HeatCell[];
  /** Columns used; can exceed the wanted count when a burst spills into later columns. */
  cols: number;
  /** For each step, the column of the latest action cell at or before it (the playhead position). */
  stepCol: number[];
}

/**
 * Time runs left to right in equal buckets of one column. Each action is one cell stacked in
 * its bucket; a bucket holds `ROWS` cells and the rest spill into the next column.
 */
export function layoutHeat(steps: Pick<Step, "ts_ms" | "action">[], wantCols: number): HeatLayout {
  const cells: HeatCell[] = [];
  const stepCol: number[] = new Array<number>(steps.length).fill(0);
  if (steps.length === 0) return { cells, cols: Math.max(1, wantCols), stepCol };
  const t0 = steps[0]!.ts_ms;
  const span = Math.max(1, steps[steps.length - 1]!.ts_ms - t0);
  const cols0 = Math.max(1, wantCols);
  let col = 0;
  let fill = 0;
  let last = -1;
  steps.forEach((s, i) => {
    if (s.action) {
      const want = Math.min(cols0 - 1, Math.floor(((s.ts_ms - t0) / span) * cols0));
      if (want > col) {
        col = want;
        fill = 0;
      }
      if (fill >= ROWS) {
        col += 1;
        fill = 0;
      }
      cells.push({ step: i, col, row: fill });
      fill += 1;
      last = col;
    }
    stepCol[i] = last;
  });
  const first = cells[0]?.col ?? 0;
  for (let i = 0; i < stepCol.length && stepCol[i]! < 0; i++) stepCol[i] = first;
  return { cells, cols: Math.max(cols0, col + 1), stepCol };
}
