import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  signal,
} from '@angular/core';
import { DecimalPipe } from '@angular/common';
import { HttpErrorResponse, httpResource } from '@angular/common/http';
import { FormsModule } from '@angular/forms';
import { MatButtonModule } from '@angular/material/button';
import { MatCardModule } from '@angular/material/card';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { MatProgressBarModule } from '@angular/material/progress-bar';

import { LastfmStatus } from '../../models';
import { MusicApi } from '../../music-api';
import { BUILD_INFO } from '../../build-info';
import { localTime } from '../../when';

/** How often the status is asked for while a download runs. */
const POLL_MS = 2000;

/** The server's own sentence for a refusal, else a fallback. */
function said(e: unknown, fallback: string): string {
  if (e instanceof HttpErrorResponse) {
    const body: unknown = e.error;
    if (typeof body === 'object' && body !== null && 'error' in body) {
      const text: unknown = body.error;
      if (typeof text === 'string') return text;
    }
  }
  return fallback;
}

/** The Last.fm link and its download. */
@Component({
  selector: 'app-settings',
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DecimalPipe,
    FormsModule,
    MatButtonModule,
    MatCardModule,
    MatFormFieldModule,
    MatInputModule,
    MatProgressBarModule,
  ],
  templateUrl: './settings.html',
  styleUrl: './settings.scss',
})
export class Settings {
  private readonly api = inject(MusicApi);

  readonly build = BUILD_INFO;
  readonly status = httpResource<LastfmStatus>(() => '/api/lastfm');
  readonly username = signal('');
  readonly busy = signal(false);
  readonly problem = signal<string | null>(null);

  readonly syncing = computed(() => (this.status.hasValue() ? this.status.value().syncing : null));
  /** Pages done as a percentage, once the first page has said how many. */
  readonly percent = computed(() => {
    const s = this.syncing();
    return s && s.total_pages > 0 ? (s.page / s.total_pages) * 100 : null;
  });

  readonly progressText = computed(() => {
    const s = this.syncing();
    if (!s) return '';
    return s.total_pages > 0
      ? `Downloading… page ${s.page} of ${s.total_pages}`
      : 'Downloading… asking Last.fm how much there is';
  });

  readonly localTime = localTime;

  constructor() {
    // While a download runs, keep asking how far it is.
    let timer: ReturnType<typeof setTimeout> | undefined;
    effect(() => {
      clearTimeout(timer);
      if (this.syncing()) timer = setTimeout(() => this.status.reload(), POLL_MS);
    });
    inject(DestroyRef).onDestroy(() => clearTimeout(timer));
  }

  link(): void {
    const name = this.username().trim();
    if (!name) return;
    this.busy.set(true);
    this.problem.set(null);
    this.api.link(name).subscribe({
      next: () => {
        this.busy.set(false);
        this.status.reload();
      },
      error: (e: unknown) => {
        this.busy.set(false);
        this.problem.set(said(e, 'Could not link that account.'));
      },
    });
  }

  syncNow(): void {
    this.busy.set(true);
    this.problem.set(null);
    this.api.syncNow().subscribe({
      next: () => {
        this.busy.set(false);
        this.status.reload();
      },
      error: (e: unknown) => {
        this.busy.set(false);
        this.problem.set(said(e, 'Could not start the download.'));
      },
    });
  }
}
