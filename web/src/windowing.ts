/** Top offset of every row (plus the total at the end) for rows of varying fixed heights. */
export function offsets(heights: number[]): number[] {
  const out = new Array<number>(heights.length + 1).fill(0);
  heights.forEach((h, i) => (out[i + 1] = out[i]! + h));
  return out;
}

/** Rows [start, end) that intersect the viewport, widened by `overscan` rows on each side. */
export function windowRange(offs: number[], scrollTop: number, viewport: number, overscan = 6): [number, number] {
  const n = offs.length - 1;
  if (n <= 0) return [0, 0];
  let lo = 0;
  let hi = n;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (offs[mid + 1]! <= scrollTop) lo = mid + 1;
    else hi = mid;
  }
  let end = lo;
  while (end < n && offs[end]! < scrollTop + viewport) end++;
  return [Math.max(0, lo - overscan), Math.min(n, end + overscan)];
}
