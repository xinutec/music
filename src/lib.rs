//! music's backend library: a person's Last.fm history kept here, and what it
//! says. The binary (`src/main.rs`) is a thin wrapper; tests live in `tests/`
//! and exercise this public surface.

pub mod config;
pub mod db;
pub mod error;
pub mod lastfm;
pub mod nextcloud;
pub mod pending_login;
pub mod routes;
pub mod session;
pub mod state;
pub mod stats;
