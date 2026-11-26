//! Reading Last.fm's `user.getRecentTracks` answers, in the shapes it really
//! sends.

use chrono::DateTime;
use music::lastfm::{LastfmError, parse_recent_tracks};

fn track(name: &str, artist: &str, album: &str, uts: Option<i64>) -> String {
    let date = uts.map_or(String::new(), |u| {
        format!(r##","date":{{"uts":"{u}","#text":"whenever"}}"##)
    });
    let now = if uts.is_none() {
        r##","@attr":{"nowplaying":"true"}"##
    } else {
        ""
    };
    format!(
        r##"{{"artist":{{"mbid":"","#text":"{artist}"}},"streamable":"0","image":[],
            "mbid":"5a1b2c3d-0000-0000-0000-000000000001",
            "album":{{"mbid":"","#text":"{album}"}},"name":"{name}","url":"u"{date}{now}}}"##
    )
}

fn answer(tracks: &str, page: u32, pages: u32, total: u64) -> String {
    format!(
        r##"{{"recenttracks":{{"track":{tracks},"@attr":{{"user":"someone","totalPages":"{pages}",
            "page":"{page}","perPage":"200","total":"{total}"}}}}}}"##
    )
}

#[test]
fn a_page_of_plays_is_read_with_its_position() {
    let body = answer(
        &format!(
            "[{},{}]",
            track(
                "Marrow",
                "Emma Ruth Rundle",
                "Marked for Death",
                Some(1_700_000_100)
            ),
            track("Brave", "Kalandra", "The Line", Some(1_700_000_000))
        ),
        2,
        5,
        999,
    );
    let page = parse_recent_tracks(&body).expect("parses");
    assert_eq!((page.page, page.total_pages, page.total), (2, 5, 999));
    assert_eq!(page.scrobbles.len(), 2);
    let first = &page.scrobbles[0];
    assert_eq!(first.artist, "Emma Ruth Rundle");
    assert_eq!(first.album, "Marked for Death");
    assert_eq!(first.track, "Marrow");
    assert_eq!(
        first.played_at,
        DateTime::from_timestamp(1_700_000_100, 0).unwrap()
    );
    // "" is "no id", not an id.
    assert_eq!(first.artist_mbid, None);
    assert_eq!(
        first.track_mbid.as_deref(),
        Some("5a1b2c3d-0000-0000-0000-000000000001")
    );
}

#[test]
fn the_song_playing_now_is_not_a_scrobble() {
    let body = answer(
        &format!(
            "[{},{}]",
            track("Live", "Band", "Album", None),
            track("Done", "Band", "Album", Some(1_700_000_000))
        ),
        1,
        1,
        1,
    );
    let page = parse_recent_tracks(&body).expect("parses");
    assert_eq!(page.scrobbles.len(), 1);
    assert_eq!(page.scrobbles[0].track, "Done");
}

#[test]
fn a_single_track_arrives_as_an_object_and_is_still_read() {
    let body = answer(&track("Only", "Band", "", Some(1_700_000_000)), 1, 1, 1);
    let page = parse_recent_tracks(&body).expect("parses");
    assert_eq!(page.scrobbles.len(), 1);
    assert_eq!(page.scrobbles[0].album, "");
}

#[test]
fn an_empty_history_has_no_plays() {
    let body = r##"{"recenttracks":{"track":[],"@attr":{"user":"x","totalPages":"0","page":"1","perPage":"200","total":"0"}}}"##;
    let page = parse_recent_tracks(body).expect("parses");
    assert!(page.scrobbles.is_empty());
    assert_eq!(page.total_pages, 0);
}

#[test]
fn an_error_answer_names_last_fms_code() {
    let err = parse_recent_tracks(r##"{"error":6,"message":"User not found"}"##).unwrap_err();
    assert!(matches!(err, LastfmError::Api { code: 6, .. }), "{err:?}");
    assert!(!err.is_transient());
    let busy =
        parse_recent_tracks(r##"{"error":29,"message":"Rate limit exceeded"}"##).unwrap_err();
    assert!(busy.is_transient(), "the rate limit is worth waiting out");
}
