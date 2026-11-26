import { Injectable, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable } from 'rxjs';

/** The writes; reads are `httpResource`s in the screens that show them. */
@Injectable({ providedIn: 'root' })
export class MusicApi {
  private readonly http = inject(HttpClient);

  /** Link a Last.fm user and start downloading their history. */
  link(username: string): Observable<void> {
    return this.http.put<void>('/api/lastfm', { username });
  }

  /** Download what is new now. */
  syncNow(): Observable<void> {
    return this.http.post<void>('/api/lastfm/sync', null);
  }
}
