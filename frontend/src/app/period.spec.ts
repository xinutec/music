import { describe, expect, it } from 'vitest';

import { localDate, params, periodQuery } from './period';

// A fixed local moment: Thursday 26 November 2026, 14:00.
const now = new Date(2026, 10, 26, 14, 0);

describe('periodQuery', () => {
  it('covers seven local days including today', () => {
    expect(periodQuery('week', now, 'Europe/London')).toEqual({
      from: '2026-11-20',
      to: '2026-11-26',
      tz: 'Europe/London',
    });
  });

  it('runs twelve months up to and including today', () => {
    expect(periodQuery('year', now, 'UTC')).toMatchObject({ from: '2025-11-27', to: '2026-11-26' });
  });

  it('starts this year on the first of January', () => {
    expect(periodQuery('ytd', now, 'UTC').from).toBe('2026-01-01');
  });

  it('leaves all time open at both ends', () => {
    expect(periodQuery('all', now, 'UTC')).toEqual({ tz: 'UTC' });
  });
});

describe('params', () => {
  it('sends only the ends a period has', () => {
    expect(params({ tz: 'UTC' }, { kind: 'artist' })).toEqual({ tz: 'UTC', kind: 'artist' });
  });

  it('pads the local date', () => {
    expect(localDate(new Date(2026, 0, 5))).toBe('2026-01-05');
  });
});
