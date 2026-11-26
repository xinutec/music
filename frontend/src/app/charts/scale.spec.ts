import { describe, expect, it } from 'vitest';

import { bucketLabel, endLabel, niceMax, rampStep, ticks } from './scale';

describe('niceMax', () => {
  it('rounds up to 1, 2 or 5 times a power of ten', () => {
    expect([0, 3, 17, 120, 1_000, 1_001].map(niceMax)).toEqual([1, 5, 20, 200, 1_000, 2_000]);
  });
});

describe('ticks', () => {
  it('splits the axis in four', () => {
    expect(ticks(200)).toEqual([0, 50, 100, 150, 200]);
  });
});

describe('bucketLabel', () => {
  it('names a day by date and a month by month and year', () => {
    expect(bucketLabel('2026-11-26', 'day')).toBe('26 Nov');
    expect(bucketLabel('2026-11-01', 'month')).toBe('Nov 2026');
    expect(bucketLabel('2026-01-01', 'year')).toBe('2026');
  });
});

describe('rampStep', () => {
  it('keeps an empty cell empty and any play at least the first step', () => {
    expect(rampStep(0, 50)).toBe(0);
    expect(rampStep(1, 50)).toBe(1);
    expect(rampStep(50, 50)).toBe(5);
  });
});

describe('endLabel', () => {
  it('adds the year to a day or a week, and leaves a month alone', () => {
    expect(endLabel('2025-11-24', 'week')).toBe('24 Nov 2025');
    expect(endLabel('2026-11-01', 'month')).toBe('Nov 2026');
    expect(endLabel(undefined, 'day')).toBe('');
  });
});
