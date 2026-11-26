-- music schema, migration 0001. Applied at boot by sqlx::migrate! (src/db.rs).
-- Append-only: never change the SQL of a shipped migration; add a new file.
--
-- Times are UTC DATETIME: the pool sets `time_zone = '+00:00'` (src/db.rs).

CREATE TABLE IF NOT EXISTS sessions (
    id           CHAR(64)     NOT NULL PRIMARY KEY,
    user_id      VARCHAR(255) NOT NULL,
    display_name VARCHAR(255) NOT NULL,
    expires_at   DATETIME     NOT NULL,
    INDEX idx_sessions_expires (expires_at)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;

-- The Last.fm user whose history a signed-in person keeps here. One each.
CREATE TABLE IF NOT EXISTS lastfm_account (
    user_id        VARCHAR(255) NOT NULL PRIMARY KEY,
    username       VARCHAR(64)  NOT NULL,
    -- The newest play stored by a COMPLETED sync, which the next one asks
    -- from. NULL until the first full download finishes.
    synced_through DATETIME     NULL,
    last_sync_at   DATETIME     NULL,
    last_error     TEXT         NULL
) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;

-- One play. Last.fm gives seconds and no id, so a play is its time, artist and
-- track, and a re-fetched page inserts nothing twice. The key holds the names as
-- `play_key`, the hex SHA-256 of artist and track (src/lastfm/sync.rs): exact at
-- any length, where an index prefix would let two long titles collide. Names are
-- case-sensitive (`utf8mb4_bin`), as Last.fm keeps them.
CREATE TABLE IF NOT EXISTS scrobble (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id     VARCHAR(255)    NOT NULL,
    played_at   DATETIME        NOT NULL,
    artist      VARCHAR(1024)   NOT NULL,
    album       VARCHAR(1024)   NOT NULL DEFAULT '',
    track       VARCHAR(1024)   NOT NULL,
    play_key    CHAR(64)        NOT NULL,
    artist_mbid CHAR(36)        NULL,
    album_mbid  CHAR(36)        NULL,
    track_mbid  CHAR(36)        NULL,
    UNIQUE KEY uq_scrobble_play (user_id, played_at, play_key),
    INDEX idx_scrobble_time (user_id, played_at)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin;

-- Every page Last.fm answered, verbatim: the archive the scrobble rows were
-- parsed from, so a parsing bug found later can be replayed against the source.
CREATE TABLE IF NOT EXISTS lastfm_page (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id    VARCHAR(255)    NOT NULL,
    fetched_at DATETIME        NOT NULL,
    -- The query that produced it: `from`, `to` and `page`.
    request    VARCHAR(255)    NOT NULL,
    body       LONGTEXT        NOT NULL,
    INDEX idx_lastfm_page_user (user_id, fetched_at)
) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin;
