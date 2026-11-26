//! Downloading a history against a stand-in Last.fm and a real MariaDB: the
//! first run takes everything, a later one only what is newer, and a run that
//! fails half way leaves nothing it cannot finish next time.

mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Query, State};
use axum::response::IntoResponse;
use axum::routing::get;
use chrono::{DateTime, Utc};
use music::lastfm::sync;
use sqlx::MySqlPool;

/// The stand-in's history: newest first, as Last.fm lists it.
#[derive(Clone, Default)]
struct Fake {
    plays: Arc<Mutex<Vec<(i64, String)>>>,
    /// A page number that answers with a lasting error until cleared.
    broken_page: Arc<Mutex<Option<u32>>>,
    per_page: usize,
}

#[derive(serde::Deserialize)]
struct Q {
    page: u32,
    from: Option<i64>,
    to: i64,
}

async fn recent(State(f): State<Fake>, Query(q): Query<Q>) -> axum::response::Response {
    if *f.broken_page.lock().unwrap() == Some(q.page) {
        // Not a transient one, so the run fails now instead of retrying.
        return (
            axum::http::StatusCode::FORBIDDEN,
            r##"{"error":10,"message":"Invalid API key"}"##,
        )
            .into_response();
    }
    let mut window: Vec<(i64, String)> = f
        .plays
        .lock()
        .unwrap()
        .iter()
        .filter(|(t, _)| q.from.is_none_or(|from| *t >= from) && *t <= q.to)
        .cloned()
        .collect();
    window.sort_by_key(|p| std::cmp::Reverse(p.0));
    let pages = window.len().div_ceil(f.per_page).max(1);
    let start = (q.page as usize - 1) * f.per_page;
    let tracks: Vec<String> = window
        .iter()
        .skip(start)
        .take(f.per_page)
        .map(|(t, name)| {
            format!(
                r##"{{"artist":{{"mbid":"","#text":"Band"}},"album":{{"mbid":"","#text":"LP"}},
                    "name":"{name}","mbid":"","date":{{"uts":"{t}"}}}}"##
            )
        })
        .collect();
    format!(
        r##"{{"recenttracks":{{"track":[{}],"@attr":{{"page":"{}","totalPages":"{pages}","total":"{}"}}}}}}"##,
        tracks.join(","),
        q.page,
        window.len()
    )
    .into_response()
}

async fn stand_in(fake: Fake) -> String {
    let app = Router::new().route("/", get(recent)).with_state(fake);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}/")
}

const USER: &str = "test-user-lastfm-sync";

async fn link(pool: &MySqlPool) {
    sqlx::query("INSERT INTO lastfm_account (user_id, username) VALUES (?, 'someone')")
        .bind(USER)
        .execute(pool)
        .await
        .unwrap();
}

async fn stored(pool: &MySqlPool) -> Vec<String> {
    sqlx::query_scalar("SELECT track FROM scrobble WHERE user_id = ? ORDER BY played_at")
        .bind(USER)
        .fetch_all(pool)
        .await
        .unwrap()
}

fn at(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(secs, 0).unwrap()
}

async fn sync_at(pool: &MySqlPool, base: &str, now: i64) -> anyhow::Result<sync::Outcome> {
    sync::run(
        pool,
        &reqwest::Client::new(),
        base,
        "key",
        USER,
        at(now),
        |_, _| {},
    )
    .await
}

#[tokio::test]
async fn the_first_run_takes_everything_and_the_next_only_what_is_new() {
    let (pool, _guard) = common::setup(USER).await;
    link(&pool).await;
    let fake = Fake {
        per_page: 2,
        ..Fake::default()
    };
    *fake.plays.lock().unwrap() = (1..=5).map(|i| (1_000 + i, format!("t{i}"))).collect();
    let base = stand_in(fake.clone()).await;

    let first = sync_at(&pool, &base, 2_000).await.expect("first run");
    assert_eq!((first.pages, first.fetched, first.stored), (3, 5, 5));
    assert_eq!(stored(&pool).await, ["t1", "t2", "t3", "t4", "t5"]);

    fake.plays.lock().unwrap().push((2_500, "t6".into()));
    let second = sync_at(&pool, &base, 3_000).await.expect("second run");
    assert_eq!(
        (second.fetched, second.stored),
        (1, 1),
        "only the play after the last run is asked for"
    );
    assert_eq!(stored(&pool).await.len(), 6);

    let pages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lastfm_page WHERE user_id = ?")
        .bind(USER)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pages, 4, "every answer is archived as received");
}

#[tokio::test]
async fn a_run_that_fails_half_way_is_finished_by_the_next() {
    let (pool, _guard) = common::setup(USER).await;
    link(&pool).await;
    let fake = Fake {
        per_page: 2,
        ..Fake::default()
    };
    *fake.plays.lock().unwrap() = (1..=5).map(|i| (1_000 + i, format!("t{i}"))).collect();
    *fake.broken_page.lock().unwrap() = Some(2);
    let base = stand_in(fake.clone()).await;

    let failed = sync_at(&pool, &base, 2_000).await;
    assert!(failed.is_err(), "page 2 refuses");
    let through: Option<chrono::NaiveDateTime> =
        sqlx::query_scalar("SELECT synced_through FROM lastfm_account WHERE user_id = ?")
            .bind(USER)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(through, None, "a failed run does not move the mark");

    *fake.broken_page.lock().unwrap() = None;
    let done = sync_at(&pool, &base, 2_000).await.expect("second try");
    assert_eq!(
        done.stored, 3,
        "what the first run stored is not stored twice"
    );
    assert_eq!(stored(&pool).await.len(), 5);
}
