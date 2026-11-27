import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { MatTooltipModule } from '@angular/material/tooltip';

import { Bucket, TimelinePoint } from '../models';
import { bucketLabel, endLabel, niceMax, ticks } from './scale';

/** Past this many bars a 2px gap each no longer fits a phone-wide plot
 *  (about 330px): 60 bars spend 118px on gaps and keep ~3.5px a bar. */
const DENSE_BARS = 60;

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
  /** More bars than a phone has room for with a 2px gap between each: the gaps
   *  cannot shrink, so the bars would, to nothing. Packed this densely they go
   *  edge to edge and read as one shape. */
  readonly dense = computed(() => this.points().length > DENSE_BARS);
  readonly first = computed(() => endLabel(this.points()[0]?.start, this.bucket()));
  readonly last = computed(() => endLabel(this.points().at(-1)?.start, this.bucket()));
}
