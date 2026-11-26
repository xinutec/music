import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { httpResource } from '@angular/common/http';
import { RouterLink } from '@angular/router';
import { MatButtonModule } from '@angular/material/button';
import { MatCardModule } from '@angular/material/card';
import { MatProgressBarModule } from '@angular/material/progress-bar';

import { Columns } from '../../charts/columns';
import { LastfmStatus, Play, Summary, TimelinePoint } from '../../models';
import { PeriodState, params } from '../../period';
import { PeriodPicker } from '../../period-picker';
import { localTime } from '../../when';

/** The period at a glance: how much, over time, and what played last. */
@Component({
  selector: 'app-overview',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    Columns,
    DecimalPipe,
    MatButtonModule,
    MatCardModule,
    MatProgressBarModule,
    PeriodPicker,
    RouterLink,
  ],
  templateUrl: './overview.html',
  styleUrl: './overview.scss',
})
export class Overview {
  readonly period = inject(PeriodState);

  readonly status = httpResource<LastfmStatus>(() => '/api/lastfm');
  readonly summary = httpResource<Summary>(() => ({
    url: '/api/stats/summary',
    params: params(this.period.query()),
  }));
  readonly timeline = httpResource<TimelinePoint[]>(
    () => ({
      url: '/api/stats/timeline',
      params: params(this.period.query(), { bucket: this.period.bucket() }),
    }),
    { defaultValue: [] },
  );
  readonly recent = httpResource<Play[]>(
    () => ({ url: '/api/plays/recent', params: { limit: 20 } }),
    { defaultValue: [] },
  );

  /** Nothing to show until a Last.fm user is linked. */
  readonly unlinked = computed(() => this.status.hasValue() && !this.status.value().username);
  readonly loading = computed(
    () => this.summary.isLoading() || this.timeline.isLoading() || this.recent.isLoading(),
  );
  readonly failed = computed(
    () => !!(this.summary.error() ?? this.timeline.error() ?? this.recent.error()),
  );

  readonly localTime = localTime;
}
