import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatSelectModule } from '@angular/material/select';

import { PRESETS, PeriodState, PresetId } from './period';

/** The period every screen is scoped to, above the content. A select rather
 *  than chips: it always holds exactly one, and its rows are the presets. */
@Component({
  selector: 'app-period-picker',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [MatFormFieldModule, MatSelectModule],
  templateUrl: './period-picker.html',
  styleUrl: './period-picker.scss',
})
export class PeriodPicker {
  readonly period = inject(PeriodState);
  readonly presets = PRESETS;

  choose(id: PresetId): void {
    this.period.preset.set(id);
  }
}
