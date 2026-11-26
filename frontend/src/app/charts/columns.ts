import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { MatTooltipModule } from '@angular/material/tooltip';

import { Bucket, TimelinePoint } from '../models';
import { bucketLabel, endLabel, niceMax, ticks } from './scale';

/** Plays over time as columns from one baseline. One series: the heading
 *  above names it, so there is no legend. Every value is also in the table. */
@Component({
  selector: 'app-columns',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DecimalPipe, MatTooltipModule],
  templateUrl: './columns.html',
  styleUrl: './columns.scss',
})
export class Columns {
  readonly points = input.required<readonly TimelinePoint[]>();
  readonly bucket = input.required<Bucket>();

  readonly top = computed(() => niceMax(Math.max(0, ...this.points().map((p) => p.plays))));
  readonly ticks = computed(() => ticks(this.top()).reverse());
  readonly bars = computed(() =>
    this.points().map((p) => ({
      label: bucketLabel(p.start, this.bucket()),
      plays: p.plays,
      height: (p.plays / this.top()) * 100,
    })),
  );
  /** The ends carry the year, so "24 Nov … 23 Nov" says which year each is. */
  readonly first = computed(() => endLabel(this.points()[0]?.start, this.bucket()));
  readonly last = computed(() => endLabel(this.points().at(-1)?.start, this.bucket()));
}
