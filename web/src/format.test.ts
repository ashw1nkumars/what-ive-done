import { describe, expect, it } from "vitest";
import { duration, elapsed } from "./format";

describe("format", () => {
  it("formats elapsed time", () => {
    expect(elapsed(0)).toBe("0:00");
    expect(elapsed(65_000)).toBe("1:05");
    expect(elapsed(3_725_000)).toBe("1:02:05");
  });

  it("formats durations", () => {
    expect(duration(null)).toBe("-");
    expect(duration(12)).toBe("12ms");
    expect(duration(4_187)).toBe("4.2s");
    expect(duration(185_000)).toBe("3m05s");
  });
});
