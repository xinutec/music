//! What the stored plays say: totals, top lists, plays over time and the
//! listening clock, for any period.
//!
//! Plays are stored in UTC. Anything that names a day or an hour is counted in
//! the reader's own time zone, so a play at 00:30 in London in summer is
//! Tuesday's, not Monday's 23:30.

use anyhow::Result;
use chrono::{DateTime, Datelike, Months, NaiveDate, NaiveDateTime, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::MySqlPool;
use ts_rs::TS;

/// A period, `from` inclusive and `to` exclusive. Either end open.
#[derive(Clone, Copy, Debug, Default)]
pub struct Range {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

impl Range {
    /// An open end is MariaDB's own limit: `DATETIME` spans years 1000 to 9999,
    /// and chrono's extremes lie outside it.
    fn bounds(self) -> (NaiveDateTime, NaiveDateTime) {
        let lo = self.from.map_or_else(
            || NaiveDate::from_ymd_opt(1000, 1, 1).expect("valid").into(),
            |t| t.naive_utc(),
        );
        let hi = self.to.map_or_else(
            || NaiveDate::from_ymd_opt(9999, 12, 31).expect("valid").into(),
            |t| t.naive_utc(),
        );
        (lo, hi)
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Summary {
    pub plays: u32,
    pub artists: u32,
    pub tracks: u32,
    /// UTC, RFC 3339; absent with no plays in the period.
    pub first: Option<String>,
    pub last: Option<String>,
}

/// A SQL count as the wire's `u32`; a count past 4 billion reads as the most.
pub fn count(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A stored UTC time on the wire: RFC 3339, to the second.
pub fn iso(t: NaiveDateTime) -> String {
    t.and_utc()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub async fn summary(pool: &MySqlPool, user_id: &str, range: Range) -> Result<Summary> {
    let (lo, hi) = range.bounds();
    let (plays, artists, tracks, first, last): (
        i64,
        i64,
        i64,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
    ) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(DISTINCT artist), COUNT(DISTINCT artist, track), \
                MIN(played_at), MAX(played_at) \
         FROM scrobble WHERE user_id = ? AND played_at >= ? AND played_at < ?",
    )
    .bind(user_id)
    .bind(lo)
    .bind(hi)
    .fetch_one(pool)
    .await?;
    Ok(Summary {
        plays: count(plays),
        artists: count(artists),
        tracks: count(tracks),
        first: first.map(iso),
        last: last.map(iso),
    })
}

/// What a top list ranks.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TopKind {
    Artist,
    Album,
    Track,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TopEntry {
    pub artist: String,
    /// Only on an album list.
    pub album: Option<String>,
    /// Only on a track list.
    pub track: Option<String>,
    pub plays: u32,
}

/// The most played, most first; a tie goes by name so the order is stable.
pub async fn top(
    pool: &MySqlPool,
    user_id: &str,
    range: Range,
    kind: TopKind,
    limit: u32,
) -> Result<Vec<TopEntry>> {
    let (lo, hi) = range.bounds();
    let sql = match kind {
        TopKind::Artist => {
            "SELECT artist, '', '', COUNT(*) AS n FROM scrobble \
             WHERE user_id = ? AND played_at >= ? AND played_at < ? \
             GROUP BY artist ORDER BY n DESC, artist LIMIT ?"
        }
        // A play with no album is not an album's play.
        TopKind::Album => {
            "SELECT artist, album, '', COUNT(*) AS n FROM scrobble \
             WHERE user_id = ? AND played_at >= ? AND played_at < ? AND album <> '' \
             GROUP BY artist, album ORDER BY n DESC, artist, album LIMIT ?"
        }
        TopKind::Track => {
            "SELECT artist, '', track, COUNT(*) AS n FROM scrobble \
             WHERE user_id = ? AND played_at >= ? AND played_at < ? \
             GROUP BY artist, track ORDER BY n DESC, artist, track LIMIT ?"
        }
    };
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(sql)
        .bind(user_id)
        .bind(lo)
        .bind(hi)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(artist, album, track, n)| TopEntry {
            artist,
            album: (kind == TopKind::Album).then_some(album),
            track: (kind == TopKind::Track).then_some(track),
            plays: count(n),
        })
        .collect())
}

/// How long one bar of the timeline is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Bucket {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TimelinePoint {
    /// The local date the bar starts on (a week starts on Monday).
    pub start: String,
    pub plays: u32,
}

/// The local date of the bucket `d` falls in.
pub fn bucket_start(d: NaiveDate, bucket: Bucket) -> NaiveDate {
    match bucket {
        Bucket::Day => d,
        Bucket::Week => d - chrono::Days::new(u64::from(d.weekday().num_days_from_monday())),
        Bucket::Month => d.with_day(1).expect("every month has a first"),
        Bucket::Year => NaiveDate::from_ymd_opt(d.year(), 1, 1).expect("every year has a first"),
    }
}

fn next_bucket(d: NaiveDate, bucket: Bucket) -> NaiveDate {
    match bucket {
        Bucket::Day => d + chrono::Days::new(1),
        Bucket::Week => d + chrono::Days::new(7),
        Bucket::Month => d + Months::new(1),
        Bucket::Year => d + Months::new(12),
    }
}

/// Plays per bucket, every bucket from the first play to the last present,
/// empty ones as 0: a gap in listening is a gap in the bars, not a missing bar.
pub fn bucket_plays(plays: &[DateTime<Utc>], tz: Tz, bucket: Bucket) -> Vec<TimelinePoint> {
    let mut counts = std::collections::BTreeMap::<NaiveDate, u32>::new();
    for t in plays {
        let day = t.with_timezone(&tz).date_naive();
        *counts.entry(bucket_start(day, bucket)).or_default() += 1;
    }
    let (Some(&first), Some(&last)) = (counts.keys().next(), counts.keys().next_back()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut d = first;
    while d <= last {
        out.push(TimelinePoint {
            start: d.to_string(),
            plays: counts.get(&d).copied().unwrap_or(0),
        });
        d = next_bucket(d, bucket);
    }
    out
}

async fn play_times(pool: &MySqlPool, user_id: &str, range: Range) -> Result<Vec<DateTime<Utc>>> {
    let (lo, hi) = range.bounds();
    let rows: Vec<NaiveDateTime> = sqlx::query_scalar(
        "SELECT played_at FROM scrobble \
         WHERE user_id = ? AND played_at >= ? AND played_at < ? ORDER BY played_at",
    )
    .bind(user_id)
    .bind(lo)
    .bind(hi)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|t| t.and_utc()).collect())
}

pub async fn timeline(
    pool: &MySqlPool,
    user_id: &str,
    range: Range,
    tz: Tz,
    bucket: Bucket,
) -> Result<Vec<TimelinePoint>> {
    Ok(bucket_plays(
        &play_times(pool, user_id, range).await?,
        tz,
        bucket,
    ))
}

/// Plays by local weekday and hour.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Clock {
    /// `counts[weekday][hour]`, Monday first, hours 0 to 23.
    pub counts: Vec<Vec<u32>>,
}

pub fn clock_of(plays: &[DateTime<Utc>], tz: Tz) -> Clock {
    let mut counts = vec![vec![0u32; 24]; 7];
    for t in plays {
        let local = t.with_timezone(&tz);
        let day = local.weekday().num_days_from_monday() as usize;
        counts[day][local.hour() as usize] += 1;
    }
    Clock { counts }
}

pub async fn clock(pool: &MySqlPool, user_id: &str, range: Range, tz: Tz) -> Result<Clock> {
    Ok(clock_of(&play_times(pool, user_id, range).await?, tz))
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Play {
    /// UTC, RFC 3339.
    pub played_at: String,
    pub artist: String,
    pub album: String,
    pub track: String,
}

/// The newest plays, newest first.
pub async fn recent(pool: &MySqlPool, user_id: &str, limit: u32) -> Result<Vec<Play>> {
    let rows: Vec<(NaiveDateTime, String, String, String)> = sqlx::query_as(
        "SELECT played_at, artist, album, track FROM scrobble \
         WHERE user_id = ? ORDER BY played_at DESC, id DESC LIMIT ?",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(t, artist, album, track)| Play {
            played_at: iso(t),
            artist,
            album,
            track,
        })
        .collect())
}
