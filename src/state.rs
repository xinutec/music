//! Shared application state.
//!
//! The login in progress is NOT held here: it rides in a signed cookie
//! (`pending_login`), so it survives a restart and does not assume one pod.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use sqlx::MySqlPool;

use crate::config::Config;

/// How far a running Last.fm download has come: pages done, of how many.
/// `total` is 0 until the first page has answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncProgress {
    pub page: u32,
    pub total: u32,
}

type Syncing = Arc<Mutex<HashMap<String, SyncProgress>>>;

#[derive(Clone)]
pub struct AppState {
    pub pool: MySqlPool,
    pub cfg: Arc<Config>,
    pub http: reqwest::Client,
    /// In memory, per pod: a run in progress is a fact about this process.
    syncing: Syncing,
}

/// Holds a user's place in [`AppState`]'s running syncs; dropping it, however
/// the run ended, frees the place.
pub struct SyncGuard {
    syncing: Syncing,
    user_id: String,
}

impl Drop for SyncGuard {
    fn drop(&mut self) {
        self.syncing
            .lock()
            .expect("sync registry poisoned")
            .remove(&self.user_id);
    }
}

impl AppState {
    pub fn new(pool: MySqlPool, cfg: Config, http: reqwest::Client) -> Self {
        Self {
            pool,
            cfg: Arc::new(cfg),
            http,
            syncing: Arc::default(),
        }
    }

    /// `None` while a run for this user is already going.
    pub fn begin_sync(&self, user_id: &str) -> Option<SyncGuard> {
        let mut map = self.syncing.lock().expect("sync registry poisoned");
        if map.contains_key(user_id) {
            return None;
        }
        map.insert(user_id.to_string(), SyncProgress::default());
        Some(SyncGuard {
            syncing: Arc::clone(&self.syncing),
            user_id: user_id.to_string(),
        })
    }

    pub fn set_sync_progress(&self, user_id: &str, page: u32, total: u32) {
        if let Some(p) = self
            .syncing
            .lock()
            .expect("sync registry poisoned")
            .get_mut(user_id)
        {
            *p = SyncProgress { page, total };
        }
    }

    pub fn sync_progress(&self, user_id: &str) -> Option<SyncProgress> {
        self.syncing
            .lock()
            .expect("sync registry poisoned")
            .get(user_id)
            .copied()
    }
}
