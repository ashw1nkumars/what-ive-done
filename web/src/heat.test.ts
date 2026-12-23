import { describe, expect, it } from "vitest";
import type { Action } from "./api";
import { layoutHeat, ROWS } from "./heat";

const action = {} as Action;
const tool = (ts_ms: number) => ({ ts_ms, action });
const plain = (ts_ms: number) => ({ ts_ms, action: null });

describe("heatmap layout", () => {
  it("places actions left to right by time", () => {
    const l = layoutHeat([tool(0), tool(500), tool(1000)], 11);
    expect(l.cells.map((c) => c.col)).toEqual([0, 5, 10]);
    expect(l.cols).toBe(11);
  });

  it("stacks a burst upward and spills past a full bucket", () => {
    const burst = Array.from({ length: ROWS + 2 }, () => tool(0)).concat([tool(1000)]);
    const l = layoutHeat(burst, 10);
    expect(l.cells.slice(0, ROWS).map((c) => c.row)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(l.cells[ROWS]).toMatchObject({ col: 1, row: 0 });
    expect(l.cells[ROWS + 1]).toMatchObject({ col: 1, row: 1 });
  });

  it("follows the playhead through events that are not actions", () => {
    const l = layoutHeat([plain(0), tool(0), plain(400), tool(1000)], 5);
    expect(l.stepCol).toEqual([0, 0, 0, 4]);
  });

  it("copes with no steps", () => {
    expect(layoutHeat([], 8)).toEqual({ cells: [], cols: 8, stepCol: [] });
  });
});
