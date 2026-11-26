import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { httpResource } from '@angular/common/http';
import { MatProgressBarModule } from '@angular/material/progress-bar';

import { Heatmap } from '../../charts/heatmap';
import { Clock } from '../../models';
import { PeriodState, params, readerZone } from '../../period';
import { PeriodPicker } from '../../period-picker';

/** When in the week you listen, in your own time zone. */
@Component({
  selector: 'app-clock',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [Heatmap, MatProgressBarModule, PeriodPicker],
  templateUrl: './clock.html',
  styleUrl: './clock.scss',
})
export class ClockView {
  readonly period = inject(PeriodState);
  readonly zone = readerZone();

  readonly clock = httpResource<Clock>(() => ({
    url: '/api/stats/clock',
    params: params(this.period.query()),
  }));

  /** No plays at any hour: an empty grid says nothing. */
  empty(c: Clock): boolean {
    return c.counts.every((day) => day.every((n) => n === 0));
  }
}
