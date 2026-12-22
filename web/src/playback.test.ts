import { describe, expect, it } from "vitest";
import { nextDelay } from "./playback";

describe("nextDelay", () => {
  it("compresses real gaps by speed", () => {
    expect(nextDelay(10_000, 10)).toBe(1000);
  });

  it("never stalls on long idle gaps or spins on tiny ones", () => {
    expect(nextDelay(600_000, 1)).toBe(1400);
    expect(nextDelay(1, 30)).toBe(60);
  });
});
