//! The signed-in API: who you are, your Last.fm link and its download, and what
//! your plays say.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use chrono::{NaiveDate, NaiveDateTime, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;
use crate::lastfm::{self, sync};
use crate::session::AuthUser;
use crate::state::AppState;
use crate::stats::{self, Bucket, Range, TopKind};

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Me {
    pub user_id: String,
    pub display_name: String,
    pub avatar_url: String,
}

/// GET /api/me
pub async fn me(State(app): State<AppState>, AuthUser(user): AuthUser) -> Json<Me> {
    Json(Me {
        avatar_url: format!("{}/avatar/{}/64", app.cfg.nc_base_url, user.user_id),
        user_id: user.user_id,
        display_name: user.display_name,
    })
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SyncState {
    pub page: u32,
    /// 0 until Last.fm has answered the first page.
    pub total_pages: u32,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LastfmStatus {
    /// False when the server has no API key: nothing can be downloaded.
    pub configured: bool,
    pub username: Option<String>,
    /// Present while a download runs.
    pub syncing: Option<SyncState>,
    /// UTC, RFC 3339.
    pub last_sync_at: Option<String>,
    pub synced_through: Option<String>,
    pub last_error: Option<String>,
    pub scrobbles: u32,
}

fn iso(t: NaiveDateTime) -> String {
    t.and_utc()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// GET /api/lastfm
pub async fn lastfm_status(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<LastfmStatus>, AppError> {
    type Row = (
        String,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        Option<String>,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT username, last_sync_at, synced_through, last_error \
         FROM lastfm_account WHERE user_id = ?",
    )
    .bind(&user.user_id)
    .fetch_optional(&app.pool)
    .await?;
    let scrobbles: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrobble WHERE user_id = ?")
        .bind(&user.user_id)
        .fetch_one(&app.pool)
        .await?;
    let (username, last_sync_at, synced_through, last_error) = match row {
        Some((u, at, through, err)) => (Some(u), at.map(iso), through.map(iso), err),
        None => (None, None, None, None),
    };
    Ok(Json(LastfmStatus {
        configured: app.cfg.lastfm_api_key.is_some(),
        username,
        syncing: app.sync_progress(&user.user_id).map(|p| SyncState {
            page: p.page,
            total_pages: p.total,
        }),
        last_sync_at,
        synced_through,
        last_error,
        scrobbles: u32::try_from(scrobbles).unwrap_or(u32::MAX),
    }))
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct LinkLastfm {
    pub username: String,
}

/// Last.fm usernames: 2 to 15 letters, digits, `_` or `-`, starting with a
/// letter. Checked here so nothing else reaches the query string.
pub fn valid_username(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && (2..=15).contains(&name.len())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// PUT /api/lastfm → link a Last.fm user and start downloading their history.
///
/// ⚠ A linked account cannot be swapped for another: its plays are already
/// here, and mixing two people's histories would be silent.
pub async fn link_lastfm(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Json(body): Json<LinkLastfm>,
) -> Result<StatusCode, AppError> {
    let name = body.username.trim();
    if !valid_username(name) {
        return Err(AppError::BadRequest(
            "That is not a Last.fm username.".into(),
        ));
    }
    let key = app
        .cfg
        .lastfm_api_key
        .clone()
        .ok_or_else(|| AppError::Upstream("This server has no Last.fm API key yet.".into()))?;
    if let Some(acct) = sync::account(&app.pool, &user.user_id).await? {
        if acct.username.eq_ignore_ascii_case(name) {
            sync::spawn(&app, &user.user_id);
            return Ok(StatusCode::ACCEPTED);
        }
        return Err(AppError::BadRequest(format!(
            "Already linked to {}; its plays are kept here.",
            acct.username
        )));
    }
    match lastfm::user_exists(&app.http, &app.cfg.lastfm_base_url, &key, name).await {
        Ok(true) => {}
        Ok(false) => {
            return Err(AppError::BadRequest(format!(
                "Last.fm has no user called {name}."
            )));
        }
        Err(e) => {
            tracing::warn!("checking the Last.fm user failed: {e}");
            return Err(AppError::Upstream(
                "Couldn't reach Last.fm — try again later.".into(),
            ));
        }
    }
    sqlx::query("INSERT INTO lastfm_account (user_id, username) VALUES (?, ?)")
        .bind(&user.user_id)
        .bind(name)
        .execute(&app.pool)
        .await?;
    sync::spawn(&app, &user.user_id);
    Ok(StatusCode::ACCEPTED)
}

/// POST /api/lastfm/sync → download what is new, now. 409 while one runs.
pub async fn sync_now(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<StatusCode, AppError> {
    if app.cfg.lastfm_api_key.is_none() {
        return Err(AppError::Upstream(
            "This server has no Last.fm API key yet.".into(),
        ));
    }
    if sync::account(&app.pool, &user.user_id).await?.is_none() {
        return Err(AppError::BadRequest("No Last.fm account is linked.".into()));
    }
    if sync::spawn(&app, &user.user_id) {
        Ok(StatusCode::ACCEPTED)
    } else {
        Ok(StatusCode::CONFLICT)
    }
}

/// The period and zone every stats query takes. `from` and `to` are local
/// dates, both included; `tz` an IANA name, UTC when absent.
#[derive(Debug, Deserialize)]
pub struct Period {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub tz: Option<String>,
}

impl Period {
    fn zone(&self) -> Result<Tz, AppError> {
        match &self.tz {
            None => Ok(Tz::UTC),
            Some(name) => name
                .parse()
                .map_err(|_| AppError::BadRequest(format!("Unknown time zone {name:?}."))),
        }
    }

    /// Local midnights, so a day means the day as the reader lived it.
    pub fn range(&self) -> Result<Range, AppError> {
        let tz = self.zone()?;
        let midnight = |d: NaiveDate| {
            tz.from_local_datetime(&d.and_time(chrono::NaiveTime::MIN))
                .earliest()
                .map(|t| t.with_timezone(&chrono::Utc))
        };
        Ok(Range {
            from: self.from.and_then(midnight),
            to: self.to.and_then(|d| d.succ_opt()).and_then(midnight),
        })
    }
}

/// GET /api/stats/summary
pub async fn summary(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Query(p): Query<Period>,
) -> Result<Json<stats::Summary>, AppError> {
    Ok(Json(
        stats::summary(&app.pool, &user.user_id, p.range()?).await?,
    ))
}

#[derive(Debug, Deserialize)]
pub struct TopQuery {
    pub kind: TopKind,
    pub limit: Option<u32>,
}

/// GET /api/stats/top?kind=artist|album|track
pub async fn top(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Query(p): Query<Period>,
    Query(q): Query<TopQuery>,
) -> Result<Json<Vec<stats::TopEntry>>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    Ok(Json(
        stats::top(&app.pool, &user.user_id, p.range()?, q.kind, limit).await?,
    ))
}

#[derive(Debug, Deserialize)]
pub struct TimelineQuery {
    pub bucket: Bucket,
}

/// GET /api/stats/timeline?bucket=day|week|month|year
pub async fn timeline(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Query(p): Query<Period>,
    Query(q): Query<TimelineQuery>,
) -> Result<Json<Vec<stats::TimelinePoint>>, AppError> {
    Ok(Json(
        stats::timeline(&app.pool, &user.user_id, p.range()?, p.zone()?, q.bucket).await?,
    ))
}

/// GET /api/stats/clock
pub async fn clock(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Query(p): Query<Period>,
) -> Result<Json<stats::Clock>, AppError> {
    Ok(Json(
        stats::clock(&app.pool, &user.user_id, p.range()?, p.zone()?).await?,
    ))
}

#[derive(Debug, Deserialize)]
pub struct RecentQuery {
    pub limit: Option<u32>,
}

/// GET /api/plays/recent
pub async fn recent(
    State(app): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<RecentQuery>,
) -> Result<Json<Vec<stats::Play>>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    Ok(Json(stats::recent(&app.pool, &user.user_id, limit).await?))
}
