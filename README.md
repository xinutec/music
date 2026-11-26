# music

A Last.fm listening history, kept here and analysed here. Each signed-in person
links their Last.fm account; music downloads every play once in full, then what
is new every hour, and shows the plays over time, the most played artists, albums
and tracks, and the listening clock (weekday × hour) for any period. At
`music.xinutec.org`, on the VPN only, behind Nextcloud sign-in.

## Stack

Rust axum + MariaDB + Angular 22 (zoneless), one image (`xinutec/music:latest`)
serving both the API and the bundle. Same shape as `life` and `fleetwatch`; the
skeleton (sign-in, sessions, health probes, telemetry, static serving) was copied
from fleetwatch, whose own was ported from life.

- `src/` — backend (main/lib split). `lastfm/` downloads, `stats.rs` answers,
  `routes/` is the HTTP layer. Wire types derive `ts-rs` →
  `frontend/src/app/generated/`.
- `frontend/` — the Angular app (`music-web`).
- `migrations/` — sqlx migrations, run at boot. Append-only.

The k8s manifests live in kubes (`code/kubes/dhall/apps/music.dhall`).
This repo builds and pushes the image; the `xinutec/music:latest` tag is the
only contract between the two.

## How the download works

- **The archive is the database.** Every page Last.fm answers is kept verbatim
  (`lastfm_page`), beside the plays parsed from it (`scrobble`), so a parsing
  bug found later can be replayed against the source. Both are in the fleet
  backup with the rest of the database.
- **A play is its time, artist and track.** Last.fm gives no id and second
  precision; re-fetching a page inserts nothing twice (`INSERT IGNORE`).
- **`synced_through` moves only when a run completes.** A run that fails half
  way leaves it, and the next run asks for the same window again; nothing is
  skipped, only repeated.
- **The window is fixed when a run starts** (`to` = now), so plays scrobbled
  meanwhile do not shift the pages under it. Pages are fetched 300 ms apart, and
  a temporary Last.fm error (5xx, rate limit) is retried with backoff.
- **One Last.fm account per person, for good.** Linking another would mix two
  histories silently, so it is refused.

Days and hours are counted in the reader's own time zone (the browser sends
it); plays are stored in UTC.

## Configuration

| Variable | |
|---|---|
| `DATABASE_URL` | `mysql://music:pw@music-db/music` |
| `SESSION_SECRET` | ≥ 32 chars; HMAC key for session cookies |
| `NC_BASE_URL`, `NC_CLIENT_ID`, `NC_CLIENT_SECRET`, `NC_REDIRECT_URI` | the Nextcloud OAuth2 client for sign-in |
| `LASTFM_API_KEY` | the app's key from last.fm/api; unset, nothing is downloaded and Settings says so |
| `LASTFM_BASE_URL` | default `https://ws.audioscrobbler.com/2.0/`; tests point it at a stand-in |
| `STATIC_DIR`, `BIND_ADDR` | default in the image: `/app/public`, `0.0.0.0:8080` |
| `DEV_LOGIN_USER` | development only: `/dev-login` signs in as this user; refused with `STATIC_DIR` set |

## Develop

```sh
./scripts/dev-db.sh                     # local MariaDB on :3307
cp .env.example .env && source .env
nix develop --command cargo run         # API on :8080
cd frontend && pnpm start               # ng serve on :4200, proxying /api
```

The gate is `nix run ../dev-lint#gate -- . gate.json` (the pre-commit hook runs
it; `scripts/setup-hooks.sh` installs the hook). It brings up its own MariaDB for
the tests, which fail rather than skip without one.
