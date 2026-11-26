//! Last.fm's API: a user's scrobbles, one page of up to 200 at a time.
//!
//! The answer's JSON has three shapes to survive: one track comes as an object
//! rather than a one-element list, an absent id is `""` rather than missing, and
//! the song playing right now is listed without a date (it is not a scrobble yet,
//! and is skipped). An error is a `200` or a `4xx`/`5xx` with
//! `{"error": n, "message": …}` in the body.

pub mod sync;

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Deserialize;

/// The most Last.fm returns per page.
pub const PAGE_SIZE: u32 = 200;

/// One play, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scrobble {
    pub played_at: DateTime<Utc>,
    pub artist: String,
    pub album: String,
    pub track: String,
    pub artist_mbid: Option<String>,
    pub album_mbid: Option<String>,
    pub track_mbid: Option<String>,
}

/// One page of a user's recent tracks.
#[derive(Debug)]
pub struct Page {
    pub scrobbles: Vec<Scrobble>,
    pub page: u32,
    pub total_pages: u32,
    pub total: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum LastfmError {
    /// Last.fm said no, with its own code: 6 is "no such user", 29 is the rate
    /// limit, 8 and 16 are its own temporary failures.
    #[error("Last.fm error {code}: {message}")]
    Api { code: i64, message: String },
    #[error("Last.fm answered HTTP {0}")]
    Http(u16),
    #[error("Last.fm's answer could not be read: {0}")]
    Parse(String),
    #[error(transparent)]
    Network(#[from] reqwest::Error),
}

impl LastfmError {
    /// Worth asking again after a pause.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Api { code, .. } => matches!(code, 8 | 11 | 16 | 29),
            Self::Http(status) => *status >= 500 || *status == 429,
            Self::Network(_) => true,
            Self::Parse(_) => false,
        }
    }
}

#[derive(Deserialize)]
struct ApiError {
    error: i64,
    message: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    Many(Vec<T>),
    One(T),
}

impl<T> OneOrMany<T> {
    fn into_vec(self) -> Vec<T> {
        match self {
            Self::Many(v) => v,
            Self::One(t) => vec![t],
        }
    }
}

#[derive(Deserialize)]
struct Envelope {
    recenttracks: RecentTracks,
}

#[derive(Deserialize)]
struct RecentTracks {
    #[serde(default)]
    track: Option<OneOrMany<RawTrack>>,
    #[serde(rename = "@attr")]
    attr: Attr,
}

/// Numbers arrive as strings.
#[derive(Deserialize)]
struct Attr {
    page: String,
    #[serde(rename = "totalPages")]
    total_pages: String,
    total: String,
}

#[derive(Deserialize)]
struct Named {
    #[serde(rename = "#text", default)]
    text: String,
    #[serde(default)]
    mbid: String,
}

#[derive(Deserialize)]
struct Uts {
    uts: String,
}

#[derive(Deserialize)]
struct RawTrack {
    name: String,
    artist: Named,
    album: Named,
    #[serde(default)]
    mbid: String,
    /// Absent on the track playing now.
    date: Option<Uts>,
}

fn mbid(s: String) -> Option<String> {
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn number<T: std::str::FromStr>(field: &str, s: &str) -> Result<T, LastfmError> {
    s.parse()
        .map_err(|_| LastfmError::Parse(format!("{field} is not a number: {s:?}")))
}

/// A `user.getRecentTracks` answer, or the error it carries instead.
pub fn parse_recent_tracks(body: &str) -> Result<Page, LastfmError> {
    if let Ok(e) = serde_json::from_str::<ApiError>(body) {
        return Err(LastfmError::Api {
            code: e.error,
            message: e.message,
        });
    }
    let env: Envelope =
        serde_json::from_str(body).map_err(|e| LastfmError::Parse(e.to_string()))?;
    let rt = env.recenttracks;
    let mut scrobbles = Vec::new();
    for t in rt.track.map(OneOrMany::into_vec).unwrap_or_default() {
        let Some(date) = t.date else { continue };
        let secs: i64 = number("date.uts", &date.uts)?;
        let played_at = DateTime::from_timestamp(secs, 0)
            .ok_or_else(|| LastfmError::Parse(format!("date.uts out of range: {secs}")))?;
        scrobbles.push(Scrobble {
            played_at,
            artist: t.artist.text,
            album: t.album.text,
            track: t.name,
            artist_mbid: mbid(t.artist.mbid),
            album_mbid: mbid(t.album.mbid),
            track_mbid: mbid(t.mbid),
        });
    }
    Ok(Page {
        scrobbles,
        page: number("page", &rt.attr.page)?,
        total_pages: number("totalPages", &rt.attr.total_pages)?,
        total: number("total", &rt.attr.total)?,
    })
}

/// The window one sync asks for: plays after `from` up to `to`, both UTC
/// seconds. `to` is fixed when the sync starts, so plays scrobbled meanwhile do
/// not shift the pages under it.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub from: Option<i64>,
    pub to: i64,
}

/// What the page query was, as kept beside its answer.
pub fn describe(window: Window, page: u32) -> String {
    match window.from {
        Some(from) => format!("from={from}&to={}&page={page}", window.to),
        None => format!("to={}&page={page}", window.to),
    }
}

/// One page, retried a few times when Last.fm stumbles. The body comes back with
/// the parse, so it can be archived as received.
pub async fn recent_tracks(
    http: &reqwest::Client,
    base: &str,
    api_key: &str,
    user: &str,
    window: Window,
    page: u32,
) -> Result<(String, Page), LastfmError> {
    let mut query: Vec<(&str, String)> = vec![
        ("method", "user.getrecenttracks".into()),
        ("user", user.into()),
        ("api_key", api_key.into()),
        ("format", "json".into()),
        ("limit", PAGE_SIZE.to_string()),
        ("page", page.to_string()),
        ("to", window.to.to_string()),
    ];
    if let Some(from) = window.from {
        query.push(("from", from.to_string()));
    }
    let mut delay = Duration::from_secs(2);
    let mut attempt = 0;
    loop {
        attempt += 1;
        match fetch_page(http, base, &query).await {
            Err(e) if e.is_transient() && attempt < 5 => {
                tracing::warn!(%user, page, attempt, "Last.fm stumbled, retrying: {e}");
                tokio::time::sleep(delay).await;
                delay *= 2;
            }
            other => return other,
        }
    }
}

async fn fetch_page(
    http: &reqwest::Client,
    base: &str,
    query: &[(&str, String)],
) -> Result<(String, Page), LastfmError> {
    let res = http.get(base).query(query).send().await?;
    let status = res.status();
    let body = res.text().await?;
    match (status.is_success(), parse_recent_tracks(&body)) {
        // An error body explains itself better than its status does.
        (_, Err(e @ LastfmError::Api { .. })) => Err(e),
        (true, Ok(page)) => Ok((body, page)),
        (true, Err(e)) => Err(e),
        (false, _) => Err(LastfmError::Http(status.as_u16())),
    }
}

/// Whether Last.fm knows `user` (`user.getInfo`; error 6 is "no such user").
pub async fn user_exists(
    http: &reqwest::Client,
    base: &str,
    api_key: &str,
    user: &str,
) -> Result<bool, LastfmError> {
    let res = http
        .get(base)
        .query(&[
            ("method", "user.getinfo"),
            ("user", user),
            ("api_key", api_key),
            ("format", "json"),
        ])
        .send()
        .await?;
    let status = res.status();
    let body = res.text().await?;
    if let Ok(e) = serde_json::from_str::<ApiError>(&body) {
        return if e.error == 6 {
            Ok(false)
        } else {
            Err(LastfmError::Api {
                code: e.error,
                message: e.message,
            })
        };
    }
    if !status.is_success() {
        return Err(LastfmError::Http(status.as_u16()));
    }
    Ok(true)
}
