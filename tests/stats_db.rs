//! The summary, top lists and recent plays against a real MariaDB.

mod common;

use chrono::DateTime;
use music::lastfm::{Scrobble, sync};
use music::stats::{self, Range, TopKind};

const USER: &str = "test-user-stats";

fn play(secs: i64, artist: &str, album: &str, track: &str) -> Scrobble {
    Scrobble {
        played_at: DateTime::from_timestamp(secs, 0).unwrap(),
        artist: artist.into(),
        album: album.into(),
        track: track.into(),
        artist_mbid: None,
        album_mbid: None,
        track_mbid: None,
    }
}

#[tokio::test]
async fn counts_rank_and_list_what_was_played() {
    let (pool, _guard) = common::setup(USER).await;
    let plays = [
        play(1_000, "Kalandra", "The Line", "Brave"),
        play(2_000, "Kalandra", "The Line", "Brave"),
        play(3_000, "Kalandra", "The Line", "Virkelighetens Etterklang"),
        play(4_000, "Emma Ruth Rundle", "Marked for Death", "Marrow"),
        play(5_000, "Single Artist", "", "Loose Song"),
    ];
    assert_eq!(sync::store(&pool, USER, &plays).await.unwrap(), 5);
    assert_eq!(
        sync::store(&pool, USER, &plays[..2]).await.unwrap(),
        0,
        "a play already kept is not kept twice"
    );

    let all = stats::summary(&pool, USER, Range::default()).await.unwrap();
    assert_eq!((all.plays, all.artists, all.tracks), (5, 3, 4));
    assert_eq!(all.first.as_deref(), Some("1970-01-01T00:16:40Z"));

    let artists = stats::top(&pool, USER, Range::default(), TopKind::Artist, 10)
        .await
        .unwrap();
    assert_eq!(artists[0].artist, "Kalandra");
    assert_eq!(artists[0].plays, 3);
    assert_eq!(artists[0].album, None);

    let albums = stats::top(&pool, USER, Range::default(), TopKind::Album, 10)
        .await
        .unwrap();
    assert_eq!(albums.len(), 2, "a play with no album is no album's");
    assert_eq!(albums[0].album.as_deref(), Some("The Line"));

    let tracks = stats::top(&pool, USER, Range::default(), TopKind::Track, 1)
        .await
        .unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(
        (tracks[0].track.as_deref(), tracks[0].plays),
        (Some("Brave"), 2)
    );

    // `to` is exclusive: the play at exactly 3000 is out.
    let early = Range {
        from: DateTime::from_timestamp(1_500, 0),
        to: DateTime::from_timestamp(3_000, 0),
    };
    assert_eq!(stats::summary(&pool, USER, early).await.unwrap().plays, 1);

    let recent = stats::recent(&pool, USER, 2).await.unwrap();
    let names: Vec<&str> = recent.iter().map(|p| p.track.as_str()).collect();
    assert_eq!(names, ["Loose Song", "Marrow"]);
}

/// Two plays at the same second whose titles differ only past the length an
/// index prefix would have compared are two plays, not one.
#[tokio::test]
async fn long_titles_that_differ_late_are_kept_apart() {
    let (pool, _guard) = common::setup(USER).await;
    let stem = "x".repeat(400);
    let plays = [
        play(9_000, "Composer", "Cycle", &format!("{stem} — part one")),
        play(9_000, "Composer", "Cycle", &format!("{stem} — part two")),
    ];
    assert_eq!(sync::store(&pool, USER, &plays).await.unwrap(), 2);
    assert_eq!(sync::store(&pool, USER, &plays).await.unwrap(), 0);
}
