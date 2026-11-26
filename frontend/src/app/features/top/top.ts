import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { httpResource } from '@angular/common/http';
import { MatButtonToggleModule } from '@angular/material/button-toggle';
import { MatProgressBarModule } from '@angular/material/progress-bar';

import { TopEntry, TopKind } from '../../models';
import { PeriodState, params } from '../../period';
import { PeriodPicker } from '../../period-picker';

/** The most played artists, albums or tracks in the period. */
@Component({
  selector: 'app-top',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DecimalPipe, MatButtonToggleModule, MatProgressBarModule, PeriodPicker],
  templateUrl: './top.html',
  styleUrl: './top.scss',
})
export class Top {
  readonly period = inject(PeriodState);
  readonly kind = signal<TopKind>('artist');

  readonly entries = httpResource<TopEntry[]>(
    () => ({
      url: '/api/stats/top',
      params: params(this.period.query(), { kind: this.kind(), limit: 50 }),
    }),
    { defaultValue: [] },
  );

  /** Bars against the most played, so the leader fills the row. */
  readonly rows = computed(() => {
    const list = this.entries.value();
    const max = Math.max(1, ...list.map((e) => e.plays));
    return list.map((e, i) => ({
      rank: i + 1,
      title: e.track ?? e.album ?? e.artist,
      by: e.track !== null || e.album !== null ? e.artist : null,
      plays: e.plays,
      width: (e.plays / max) * 100,
    }));
  });

  setKind(kind: TopKind): void {
    this.kind.set(kind);
  }
}
