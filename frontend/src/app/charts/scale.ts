/** A clean top for an axis: the first 1, 2 or 5 × 10ⁿ at or above `max`. */
export function niceMax(max: number): number {
  if (max <= 0) return 1;
  const step = 10 ** Math.floor(Math.log10(max));
  for (const m of [1, 2, 5, 10]) {
    if (m * step >= max) return m * step;
  }
  return 10 * step;
}

/** Evenly spaced ticks from 0 to `top`, four intervals. */
export function ticks(top: number): number[] {
  return [0, 1, 2, 3, 4].map((i) => (top * i) / 4);
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** How a bucket's start date reads under the bars. `start` is `YYYY-MM-DD`. */
export function bucketLabel(start: string, bucket: 'day' | 'week' | 'month' | 'year'): string {
  const [y, m, d] = start.split('-').map(Number);
  const month = MONTHS[(m ?? 1) - 1] ?? '';
  switch (bucket) {
    case 'day':
    case 'week':
      return `${d} ${month}`;
    case 'month':
      return `${month} ${y}`;
    case 'year':
      return String(y);
  }
}

/** An end of the axis: as [bucketLabel], with the year where it would not say. */
export function endLabel(
  start: string | undefined,
  bucket: 'day' | 'week' | 'month' | 'year',
): string {
  if (!start) return '';
  const label = bucketLabel(start, bucket);
  return bucket === 'day' || bucket === 'week' ? `${label} ${start.slice(0, 4)}` : label;
}

/** Steps on the heat ramp: five is as many as one hue holds with every
 *  neighbour visibly apart (checked by the palette validator, light and dark). */
export const RAMP_STEPS = 5;

/** The ramp's step, 1 to [RAMP_STEPS], for `n` of `max`; 0 for none. */
export function rampStep(n: number, max: number): number {
  if (n <= 0 || max <= 0) return 0;
  return Math.max(1, Math.ceil((n / max) * RAMP_STEPS));
}
