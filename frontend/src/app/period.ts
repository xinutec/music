import { Injectable, computed, signal } from '@angular/core';

import { Bucket } from './models';

/** The periods every screen can be scoped to, newest-heavy first. */
export type PresetId = 'week' | 'month' | 'year' | 'ytd' | 'all';

export interface Preset {
  readonly id: PresetId;
  readonly label: string;
  /** The bar length that suits the period's width on a phone. */
  readonly bucket: Bucket;
}

export const PRESETS: readonly Preset[] = [
  { id: 'week', label: '7 days', bucket: 'day' },
  { id: 'month', label: '30 days', bucket: 'day' },
  { id: 'year', label: '12 months', bucket: 'week' },
  { id: 'ytd', label: 'This year', bucket: 'week' },
  { id: 'all', label: 'All time', bucket: 'month' },
];

/** What the stats API takes: local dates, both ends included, and the zone. */
export interface PeriodQuery {
  readonly from?: string;
  readonly to?: string;
  readonly tz: string;
}

/** `YYYY-MM-DD` of the local calendar date. */
export function localDate(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** The dates a preset covers on `now`'s local calendar, today included. */
export function periodQuery(id: PresetId, now: Date, tz: string): PeriodQuery {
  const back = (days: number) => {
    const d = new Date(now);
    d.setDate(d.getDate() - days);
    return localDate(d);
  };
  const to = localDate(now);
  switch (id) {
    case 'week':
      return { from: back(6), to, tz };
    case 'month':
      return { from: back(29), to, tz };
    case 'year': {
      const d = new Date(now);
      d.setFullYear(d.getFullYear() - 1);
      d.setDate(d.getDate() + 1);
      return { from: localDate(d), to, tz };
    }
    case 'ytd':
      return { from: `${now.getFullYear()}-01-01`, to, tz };
    case 'all':
      return { tz };
  }
}

/** The reader's IANA zone, so a day is the day as they lived it. */
export function readerZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
}

/** One period for every screen: switching tabs keeps what was chosen. */
@Injectable({ providedIn: 'root' })
export class PeriodState {
  readonly preset = signal<PresetId>('year');
  readonly query = computed(() => periodQuery(this.preset(), new Date(), readerZone()));
  readonly bucket = computed(
    () => PRESETS.find((p) => p.id === this.preset())?.bucket ?? 'month',
  );
}

/** Query parameters with the absent ones left out. */
export function params(
  q: PeriodQuery,
  extra: Record<string, string | number> = {},
): Record<string, string | number> {
  const out: Record<string, string | number> = { tz: q.tz, ...extra };
  if (q.from) out['from'] = q.from;
  if (q.to) out['to'] = q.to;
  return out;
}
