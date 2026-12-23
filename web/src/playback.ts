import { useCallback, useEffect, useState } from "react";

export const SPEEDS = [1, 2, 5, 10, 30] as const;

const MIN_DELAY_MS = 60;
const MAX_DELAY_MS = 1400;

/** Real gap between two steps, compressed by speed and clamped so replay never stalls. */
export function nextDelay(gapMs: number, speed: number): number {
  return Math.min(MAX_DELAY_MS, Math.max(MIN_DELAY_MS, gapMs / speed));
}

export interface Playback {
  cursor: number;
  playing: boolean;
  speed: number;
  seek: (n: number) => void;
  /** Move to a step without clamping, for use right before the step list changes. */
  jump: (n: number) => void;
  step: (delta: number) => void;
  toggle: () => void;
  setSpeed: (s: number) => void;
}

/** Replay cursor over `times` (one timestamp per step). */
export function usePlayback(times: number[]): Playback {
  const [cursor, setCursor] = useState(0);
  const [wantPlay, setWantPlay] = useState(false);
  const [speed, setSpeed] = useState<number>(5);
  const last = Math.max(0, times.length - 1);
  const at = Math.min(cursor, last);
  // Playback stops by itself at the last step.
  const playing = wantPlay && at < last;

  const seek = useCallback((n: number) => setCursor(Math.min(last, Math.max(0, Math.round(n)))), [last]);
  const step = useCallback((d: number) => setCursor((c) => Math.min(last, Math.max(0, Math.min(c, last) + d))), [last]);

  useEffect(() => {
    if (!playing) return;
    const gap = (times[at + 1] ?? 0) - (times[at] ?? 0);
    const id = setTimeout(() => setCursor(at + 1), nextDelay(gap, speed));
    return () => clearTimeout(id);
  }, [playing, at, speed, times]);

  const toggle = useCallback(() => {
    if (playing) {
      setWantPlay(false);
      return;
    }
    // Pressing play at the end starts over.
    if (at >= last) setCursor(0);
    setWantPlay(true);
  }, [playing, at, last]);

  const jump = useCallback((n: number) => setCursor(Math.max(0, n)), []);

  return { cursor: at, playing, speed, seek, jump, step, toggle, setSpeed };
}
