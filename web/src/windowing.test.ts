import { describe, expect, it } from "vitest";
import { offsets, windowRange } from "./windowing";

describe("windowing", () => {
  const offs = offsets([40, 40, 20, 40, 20, 40]);

  it("accumulates offsets", () => {
    expect(offs).toEqual([0, 40, 80, 100, 140, 160, 200]);
  });

  it("returns the visible rows with overscan", () => {
    expect(windowRange(offs, 0, 50, 0)).toEqual([0, 2]);
    expect(windowRange(offs, 85, 40, 0)).toEqual([2, 4]);
    expect(windowRange(offs, 85, 40, 1)).toEqual([1, 5]);
  });

  it("clamps at the ends and handles empty lists", () => {
    expect(windowRange(offs, 190, 400, 3)).toEqual([2, 6]);
    expect(windowRange([0], 0, 100)).toEqual([0, 0]);
  });
});
