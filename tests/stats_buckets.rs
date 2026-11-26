//! Counting plays into days, weeks, months and the clock, in the reader's own
//! time zone.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Europe::London;
use music::stats::{Bucket, bucket_plays, bucket_start, clock_of};

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn day(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

#[test]
fn a_week_starts_on_monday_and_a_month_on_the_first() {
    // 2026-11-26 was a Thursday.
    assert_eq!(
        bucket_start(day("2026-11-26"), Bucket::Week),
        day("2026-11-23")
    );
    assert_eq!(
        bucket_start(day("2026-11-23"), Bucket::Week),
        day("2026-11-23")
    );
    assert_eq!(
        bucket_start(day("2026-11-26"), Bucket::Month),
        day("2026-11-01")
    );
    assert_eq!(
        bucket_start(day("2026-11-26"), Bucket::Year),
        day("2026-01-01")
    );
}

#[test]
fn a_play_after_midnight_in_summer_belongs_to_the_local_day() {
    // 23:30 UTC on 1 July is 00:30 on 2 July in London.
    let points = bucket_plays(&[utc("2026-07-01T23:30:00Z")], London, Bucket::Day);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].start, "2026-07-02");
}

#[test]
fn a_quiet_month_is_a_zero_bar_not_a_missing_one() {
    let plays = [
        utc("2026-01-10T12:00:00Z"),
        utc("2026-01-11T12:00:00Z"),
        utc("2026-03-05T12:00:00Z"),
    ];
    let points = bucket_plays(&plays, London, Bucket::Month);
    let got: Vec<(&str, u32)> = points.iter().map(|p| (p.start.as_str(), p.plays)).collect();
    assert_eq!(
        got,
        [("2026-01-01", 2), ("2026-02-01", 0), ("2026-03-01", 1)]
    );
}

#[test]
fn no_plays_draw_no_bars() {
    assert!(bucket_plays(&[], London, Bucket::Day).is_empty());
}

#[test]
fn the_clock_counts_local_weekday_and_hour() {
    // Thursday 26 Nov 2026, 09:15 GMT (London is on GMT then), and a Monday
    // 00:30 BST that is still Sunday in UTC.
    let clock = clock_of(
        &[utc("2026-11-26T09:15:00Z"), utc("2026-07-05T23:30:00Z")],
        London,
    );
    assert_eq!(clock.counts.len(), 7);
    assert!(clock.counts.iter().all(|h| h.len() == 24));
    assert_eq!(clock.counts[3][9], 1, "Thursday 09:00");
    assert_eq!(clock.counts[0][0], 1, "Monday 00:00 local");
    assert_eq!(clock.counts.iter().flatten().sum::<u32>(), 2);
}
