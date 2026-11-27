import { expect, test, type Page } from '@playwright/test';
import {
  expectCleanLayout,
  expectRecoversFromMissingBundle,
  expectViewportIsPhone,
} from '@xinutec/ui-harness';
import { routesFrom, screens } from '@xinutec/ui-harness/routes';

import type {
  Clock,
  LastfmStatus,
  Play,
  Summary,
  TimelinePoint,
  TopEntry,
} from '../src/app/models';

/**
 * Phone-width layout checks for music (412px). Every screen: no text
 * collisions, nothing spilling past the viewport. The backend is mocked with
 * busy fixtures — long and unbreakable names, a full year of bars, a full
 * clock — so each screen renders at its fullest. The names are invented.
 */

// Hostile names: a long album title, and an artist written as one unbreakable
// token, the shape that spills past a phone if nothing lets it wrap.
const LONG_ALBUM = 'Marked for Death (Deluxe Edition, Remastered with Bonus Live Recordings)';
const UNBROKEN = 'Kalandraxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx';

const STATUS = {
  configured: true,
  username: 'someone',
  syncing: null,
  last_sync_at: '2026-11-26T14:00:00Z',
  synced_through: '2026-11-26T13:58:12Z',
  last_error: null,
  scrobbles: 123_456,
} satisfies LastfmStatus;

const SUMMARY = {
  plays: 123_456,
  artists: 2_345,
  tracks: 12_345,
  first: '2009-03-01T10:00:00Z',
  last: '2026-11-26T13:58:12Z',
} satisfies Summary;

/** `YYYY-MM-DD` from local fields: a bar's start is a calendar date. */
const ymd = (d: Date): string =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

const TIMELINE: TimelinePoint[] = Array.from({ length: 53 }, (_, i) => ({
  start: ymd(new Date(2025, 10, 24 + i * 7)),
  plays: (i * 37) % 400,
}));

const TOP: TopEntry[] = [
  { artist: UNBROKEN, album: null, track: 'Brave', plays: 1_234 },
  { artist: 'Emma Ruth Rundle', album: null, track: LONG_ALBUM, plays: 987 },
  ...Array.from({ length: 30 }, (_, i) => ({
    artist: `Artist ${i}`,
    album: null,
    track: `Track ${i}`,
    plays: 500 - i * 10,
  })),
];

const CLOCK = {
  counts: Array.from({ length: 7 }, (_, d) =>
    Array.from({ length: 24 }, (_, h) => (d * 31 + h * 17) % 90),
  ),
} satisfies Clock;

const RECENT: Play[] = [
  { played_at: '2026-11-26T13:58:12Z', artist: UNBROKEN, album: LONG_ALBUM, track: LONG_ALBUM },
  { played_at: '2026-11-26T13:54:01Z', artist: 'Кино', album: 'Группа крови', track: 'Кукушка' },
  { played_at: '2026-11-26T13:50:40Z', artist: '王菲', album: '', track: '红豆' },
];

async function mockApi(
  page: Page,
  status: LastfmStatus = STATUS,
  timeline: TimelinePoint[] = TIMELINE,
): Promise<void> {
  await page.route('**/api/lastfm', (r) => r.fulfill({ json: status }));
  await page.route('**/api/stats/summary**', (r) => r.fulfill({ json: SUMMARY }));
  await page.route('**/api/stats/timeline**', (r) => r.fulfill({ json: timeline }));
  await page.route('**/api/stats/top**', (r) => r.fulfill({ json: TOP }));
  await page.route('**/api/stats/clock**', (r) => r.fulfill({ json: CLOCK }));
  await page.route('**/api/plays/recent**', (r) => r.fulfill({ json: RECENT }));
}

/** Every screen in the route table (`routes.json`), not only those a test opens. */
for (const { route, url } of screens(routesFrom('e2e/routes.json'), {})) {
  test(`${route} lays out cleanly @ phone width`, async ({ page }, testInfo) => {
    await mockApi(page);
    await page.goto(url);
    await page.waitForLoadState('networkidle');
    await expectCleanLayout(page, testInfo);
  });
}

test('the suite really runs at phone geometry', async ({ page }) => {
  await mockApi(page);
  await page.goto('/');
  await expectViewportIsPhone(page);
});

// A service worker can serve an index naming a bundle a later deploy removed, and
// the app's own update handling is inside that bundle. The recovery is inline in
// `src/index.html`; this is the check that it is there and works.
test('a bundle a deploy removed reloads into the app, not a blank screen', async ({ page }) => {
  await mockApi(page);
  await expectRecoversFromMissingBundle(page, '/', 'text=Recently played');
});

test('overview — figures, a year of bars and long names fit @ phone width', async ({
  page,
}, testInfo) => {
  await mockApi(page);
  await page.goto('/');
  await page.getByText('Recently played').waitFor();
  await page.getByText('Кукушка').waitFor();
  await expectCleanLayout(page, testInfo);
});

test('top — tracks with an unbreakable artist fit @ phone width', async ({ page }, testInfo) => {
  await mockApi(page);
  await page.goto('/top');
  await page.getByRole('radio', { name: 'Tracks' }).click();
  await page.getByText('Brave').waitFor();
  await expectCleanLayout(page, testInfo);
});

test('clock — the full grid fits @ phone width', async ({ page }, testInfo) => {
  await mockApi(page);
  await page.goto('/clock');
  await page.locator('app-heatmap .cell').first().waitFor();
  await expectCleanLayout(page, testInfo);
});

test('settings — a download in progress lays out cleanly @ phone width', async ({
  page,
}, testInfo) => {
  await mockApi(page, { ...STATUS, syncing: { page: 123, total_pages: 618 } });
  await page.goto('/settings');
  await page.getByText('page 123 of 618').waitFor();
  await expectCleanLayout(page, testInfo);
});

test('settings — not linked yet shows the form @ phone width', async ({ page }, testInfo) => {
  await mockApi(page, {
    ...STATUS,
    username: null,
    last_sync_at: null,
    synced_through: null,
    scrobbles: 0,
  });
  await page.goto('/settings');
  await page.getByLabel('Last.fm username').waitFor();
  await expectCleanLayout(page, testInfo);
});

// All time is one bar a month: 18 years is 220 bars, more than a phone has room
// for with a gap between each. The gaps cannot shrink, so the bars would, to
// nothing, and the chart would draw empty.
test('overview — eighteen years of months still draws its bars @ phone width', async ({
  page,
}) => {
  const months: TimelinePoint[] = Array.from({ length: 220 }, (_, i) => ({
    start: ymd(new Date(2008, 7 + i, 1)),
    plays: 400 + ((i * 53) % 900),
  }));
  await mockApi(page, STATUS, months);
  await page.goto('/');
  await page.getByText('Recently played').waitFor();
  const widths = await page
    .locator('app-columns .bar')
    .evaluateAll((bars) => bars.map((b) => b.getBoundingClientRect().width));
  expect(widths).toHaveLength(220);
  expect(Math.min(...widths)).toBeGreaterThan(0.5);
});
