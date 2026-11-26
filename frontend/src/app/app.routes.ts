import { Routes } from '@angular/router';

import { ClockView } from './features/clock/clock';
import { Overview } from './features/overview/overview';
import { Settings } from './features/settings/settings';
import { Top } from './features/top/top';

// Eager components (the fleet forbids lazy loadComponent): four small views,
// nothing to code-split. Each is a tab of its own, so none has an up.
export const routes: Routes = [
  { path: '', component: Overview, title: 'Music' },
  { path: 'top', component: Top, title: 'Music — top', data: { top: true } },
  { path: 'clock', component: ClockView, title: 'Music — clock', data: { top: true } },
  { path: 'settings', component: Settings, title: 'Music — settings', data: { top: true } },
  { path: '**', redirectTo: '' },
];
