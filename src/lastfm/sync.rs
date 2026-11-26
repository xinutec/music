//! Bringing a user's Last.fm history home: the first run downloads all of it,
//! later runs only what is newer than the last completed one.
//!
//! ⚠ **`synced_through` moves only when a run COMPLETES.** A run that dies half
//! way leaves it where it was, and the next asks for the same window again;
//! re-inserting what is already there is a no-op (`INSERT IGNORE` on the play's
//! key), so an interrupted download costs time and never a gap.

use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sqlx::{MySql, MySqlPool, QueryBuilder};

use super::{LastfmError, Scrobble, Window, describe, recent_tracks};
use crate::state::AppState;

/// Last.fm asks for at most five requests a second; this stays well under.
const BETWEEN_PAGES: std::time::Duration = std::time::Duration::from_millis(300);

pub struct Account {
    pub username: String,
    pub synced_through: Option<DateTime<Utc>>,
}

pub async fn account(pool: &MySqlPool, user_id: &str) -> Result<Option<Account>> {
    let row: Option<(String, Option<chrono::NaiveDateTime>)> =
        sqlx::query_as("SELECT username, synced_through FROM lastfm_account WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(username, through)| Account {
        username,
        synced_through: through.map(|t| t.and_utc()),
    }))
}

/// Every linked user, for the hourly round.
pub async fn linked_users(pool: &MySqlPool) -> Result<Vec<String>> {
    Ok(
        sqlx::query_scalar("SELECT user_id FROM lastfm_account ORDER BY user_id")
            .fetch_all(pool)
            .await?,
    )
}

/// A play's identity beside its time: the hex SHA-256 of artist and track,
/// separated by a byte neither can contain.
pub fn play_key(artist: &str, track: &str) -> String {
    let mut h = Sha256::new();
    h.update(artist.as_bytes());
    h.update([0u8]);
    h.update(track.as_bytes());
    hex::encode(h.finalize())
}

/// Inserts what is not there yet; the number newly stored.
pub async fn store(pool: &MySqlPool, user_id: &str, plays: &[Scrobble]) -> Result<u64> {
    if plays.is_empty() {
        return Ok(0);
    }
    let mut q: QueryBuilder<MySql> = QueryBuilder::new(
        "INSERT IGNORE INTO scrobble \
         (user_id, played_at, artist, album, track, play_key, artist_mbid, album_mbid, \
          track_mbid) ",
    );
    q.push_values(plays, |mut row, p| {
        row.push_bind(user_id)
            .push_bind(p.played_at.naive_utc())
            .push_bind(&p.artist)
            .push_bind(&p.album)
            .push_bind(&p.track)
            .push_bind(play_key(&p.artist, &p.track))
            .push_bind(&p.artist_mbid)
            .push_bind(&p.album_mbid)
            .push_bind(&p.track_mbid);
    });
    Ok(q.build().execute(pool).await?.rows_affected())
}

async fn archive(pool: &MySqlPool, user_id: &str, request: &str, body: &str) -> Result<()> {
    sqlx::query("INSERT INTO lastfm_page (user_id, fetched_at, request, body) VALUES (?, ?, ?, ?)")
        .bind(user_id)
        .bind(Utc::now().naive_utc())
        .bind(request)
        .bind(body)
        .execute(pool)
        .await?;
    Ok(())
}

/// What one completed run did.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub pages: u32,
    pub fetched: u64,
    pub stored: u64,
}

/// One run for one user. `progress` hears `(page, total_pages)` after each page.
// dev-lint: allow-sqlx each archived page commits alone on purpose: the source is kept even when a later page or the final mark fails, and the mark moves only after the last page
pub async fn run(
    pool: &MySqlPool,
    http: &reqwest::Client,
    base: &str,
    api_key: &str,
    user_id: &str,
    now: DateTime<Utc>,
    mut progress: impl FnMut(u32, u32),
) -> Result<Outcome> {
    let acct = account(pool, user_id)
        .await?
        .ok_or_else(|| anyhow!("no Last.fm account is linked"))?;
    let window = Window {
        from: acct.synced_through.map(|t| t.timestamp() + 1),
        to: now.timestamp(),
    };
    let mut newest = acct.synced_through;
    let mut outcome = Outcome {
        pages: 0,
        fetched: 0,
        stored: 0,
    };
    let mut page = 1;
    loop {
        let (body, got) = recent_tracks(http, base, api_key, &acct.username, window, page)
            .await
            .map_err(explain)?;
        archive(pool, user_id, &describe(window, page), &body).await?;
        outcome.stored += store(pool, user_id, &got.scrobbles).await?;
        outcome.fetched += got.scrobbles.len() as u64;
        outcome.pages = page;
        if let Some(latest) = got.scrobbles.iter().map(|s| s.played_at).max() {
            newest = newest.max(Some(latest));
        }
        progress(page, got.total_pages);
        if page >= got.total_pages {
            break;
        }
        page += 1;
        tokio::time::sleep(BETWEEN_PAGES).await;
    }
    sqlx::query(
        "UPDATE lastfm_account SET synced_through = ?, last_sync_at = ?, last_error = NULL \
         WHERE user_id = ?",
    )
    .bind(newest.map(|t| t.naive_utc()))
    .bind(now.naive_utc())
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(outcome)
}

/// Sentences for the settings page.
fn explain(e: LastfmError) -> anyhow::Error {
    match e {
        LastfmError::Api { code: 6, .. } => anyhow!("Last.fm has no user by that name"),
        LastfmError::Api { code: 10, .. } => anyhow!("Last.fm refused this app's API key"),
        LastfmError::Api { code: 17, .. } => {
            anyhow!("this Last.fm profile hides its listening history")
        }
        other => anyhow::Error::new(other).context("downloading from Last.fm"),
    }
}

/// [`run`] for a user through the app: reports progress, and records a failure
/// on the account rather than only in the log.
// dev-lint: allow-sqlx each archived page commits alone on purpose: the source is kept even when a later page or the final mark fails, and the mark moves only after the last page
pub async fn run_for(app: &AppState, user_id: &str) -> Result<Outcome> {
    let key = app
        .cfg
        .lastfm_api_key
        .clone()
        .context("no Last.fm API key is configured")?;
    let tracker = app.clone();
    let uid = user_id.to_string();
    let result = run(
        &app.pool,
        &app.http,
        &app.cfg.lastfm_base_url,
        &key,
        user_id,
        Utc::now(),
        move |page, total| tracker.set_sync_progress(&uid, page, total),
    )
    .await;
    if let Err(e) = &result {
        sqlx::query("UPDATE lastfm_account SET last_sync_at = ?, last_error = ? WHERE user_id = ?")
            .bind(Utc::now().naive_utc())
            .bind(format!("{e:#}"))
            .bind(user_id)
            .execute(&app.pool)
            .await?;
    }
    result
}

/// Starts a run in the background unless one is already going for this user;
/// `false` if it was.
// dev-lint: allow-sqlx each archived page commits alone on purpose: the source is kept even when a later page or the final mark fails, and the mark moves only after the last page
pub fn spawn(app: &AppState, user_id: &str) -> bool {
    let Some(guard) = app.begin_sync(user_id) else {
        return false;
    };
    let app = app.clone();
    let user_id = user_id.to_string();
    tokio::spawn(async move {
        let _guard = guard;
        match run_for(&app, &user_id).await {
            Ok(o) => tracing::info!(
                user = %user_id,
                pages = o.pages,
                fetched = o.fetched,
                stored = o.stored,
                "Last.fm sync done"
            ),
            Err(e) => tracing::warn!(user = %user_id, "Last.fm sync failed: {e:#}"),
        }
    });
    true
}

/// Every hour, each linked user in turn.
// dev-lint: allow-sqlx each archived page commits alone on purpose: the source is kept even when a later page or the final mark fails, and the mark moves only after the last page
pub async fn hourly(app: AppState) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        if app.cfg.lastfm_api_key.is_none() {
            continue;
        }
        let users = match linked_users(&app.pool).await {
            Ok(u) => u,
            Err(e) => {
                tracing::warn!("listing Last.fm accounts failed: {e:#}");
                continue;
            }
        };
        for user_id in users {
            let Some(guard) = app.begin_sync(&user_id) else {
                continue;
            };
            if let Err(e) = run_for(&app, &user_id).await {
                tracing::warn!(user = %user_id, "hourly Last.fm sync failed: {e:#}");
            }
            drop(guard);
        }
    }
}
