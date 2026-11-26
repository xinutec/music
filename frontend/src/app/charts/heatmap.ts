import { ChangeDetectionStrategy, Component, computed, input } from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { MatTooltipModule } from '@angular/material/tooltip';

import { rampStep } from './scale';

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** Plays by local weekday and hour, on one hue light to dark. */
@Component({
  selector: 'app-heatmap',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DecimalPipe, MatTooltipModule],
  templateUrl: './heatmap.html',
  styleUrl: './heatmap.scss',
})
export class Heatmap {
  /** `counts[weekday][hour]`, Monday first. */
  readonly counts = input.required<readonly (readonly number[])[]>();

  readonly hours = Array.from({ length: 24 }, (_, h) => h);
  readonly max = computed(() => Math.max(0, ...this.counts().flat()));
  readonly rows = computed(() =>
    this.counts().map((hours, d) => ({
      day: DAYS[d] ?? '',
      cells: hours.map((n, h) => ({
        n,
        // An hour with no plays keeps the plain cell colour (heatmap.scss).
        fill: n > 0 ? `var(--heat-${rampStep(n, this.max())})` : null,
        tip: `${DAYS[d] ?? ''} ${String(h).padStart(2, '0')}:00 · ${n.toLocaleString()} plays`,
      })),
    })),
  );
}
