//! Runtime configuration, read from the environment at startup.
//!
//! Secrets come from the environment (a k8s secret in deployment, a `.env`-style
//! shell locally). Nothing here is hard-coded.

use anyhow::{Context, Result};

#[derive(Clone, Debug)]
pub struct Config {
    /// MariaDB connection string, e.g. `mysql://music:pw@host/music`.
    pub database_url: String,
    /// Address to bind the HTTP server to.
    pub bind_addr: String,

    /// Directory of the built Angular bundle to serve (with SPA fallback). When
    /// unset the server is API-only — e.g. in dev, where `ng serve` proxies.
    pub static_dir: Option<String>,

    /// The app's Last.fm API key (last.fm/api). Unset: nothing is downloaded,
    /// and the settings page says why.
    pub lastfm_api_key: Option<String>,
    /// Where Last.fm's API answers; a test points it at a stand-in.
    pub lastfm_base_url: String,

    /// HMAC key for signing session cookies.
    pub session_secret: String,
    /// Nextcloud base URL, e.g. `https://dash.xinutec.org` (no trailing slash).
    pub nc_base_url: String,
    /// OAuth2 client id + secret registered in Nextcloud for this app.
    pub nc_client_id: String,
    pub nc_client_secret: String,
    /// Must match the redirect URI registered for the OAuth2 client.
    pub nc_redirect_uri: String,
    /// DEV ONLY. When set, `/dev-login` mints a session for this user id with no
    /// Nextcloud round-trip. Unset in production, so the route stays unmounted.
    pub dev_login_user: Option<String>,
}

/// Last.fm's API root.
pub const LASTFM_BASE_URL: &str = "https://ws.audioscrobbler.com/2.0/";

fn env(key: &str) -> Result<String> {
    std::env::var(key).with_context(|| format!("missing required env var {key}"))
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Minimum accepted `SESSION_SECRET` length. 32 chars ≈ 256 bits of key material.
pub const MIN_SESSION_SECRET_LEN: usize = 32;

/// The session secret is the HMAC key over the cookie. The id it signs is already
/// a 256-bit random DB-backed token, so a strong secret is defence-in-depth — but
/// there is no reason to accept a trivially weak key. Reject at boot.
pub fn check_session_secret(secret: &str) -> Result<()> {
    if secret.len() < MIN_SESSION_SECRET_LEN {
        anyhow::bail!(
            "SESSION_SECRET is too short ({} chars) — use at least {MIN_SESSION_SECRET_LEN} \
             (e.g. `openssl rand -hex 32`)",
            secret.len()
        );
    }
    Ok(())
}

/// Fail closed on the dev auth bypass. `/dev-login` mints a session with no
/// Nextcloud check, so it must never be reachable in a real deployment. Production
/// is the config that serves the static bundle (STATIC_DIR set); dev is API-only
/// with `ng serve` proxying /api. If the bypass is enabled alongside static
/// serving, that's a misconfiguration we refuse to boot on — a crashloop instead
/// of an open door.
pub fn check_dev_login_safe(dev_login_user: Option<&str>, static_dir: Option<&str>) -> Result<()> {
    if dev_login_user.is_some() && static_dir.is_some() {
        anyhow::bail!(
            "DEV_LOGIN_USER is set while serving a static bundle (STATIC_DIR) — the \
             /dev-login auth bypass must never be enabled in a production deployment"
        );
    }
    Ok(())
}

impl Config {
    pub fn from_env() -> Result<Self> {
        // Fail fast at boot if the NC base URL is malformed, rather than
        // panicking inside the /login handler at first request.
        let nc_base_url = env("NC_BASE_URL")?.trim_end_matches('/').to_string();
        let parsed = url::Url::parse(&nc_base_url)
            .with_context(|| format!("NC_BASE_URL is not a valid URL: {nc_base_url:?}"))?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host().is_none() {
            anyhow::bail!("NC_BASE_URL must be an http(s) URL with a host: {nc_base_url:?}");
        }

        let session_secret = env("SESSION_SECRET")?;
        check_session_secret(&session_secret)?;

        let static_dir = std::env::var("STATIC_DIR").ok();
        let dev_login_user = std::env::var("DEV_LOGIN_USER").ok();
        check_dev_login_safe(dev_login_user.as_deref(), static_dir.as_deref())?;

        Ok(Self {
            database_url: env("DATABASE_URL")?,
            bind_addr: env_or("BIND_ADDR", "0.0.0.0:8080"),
            static_dir,
            lastfm_api_key: std::env::var("LASTFM_API_KEY")
                .ok()
                .filter(|k| !k.trim().is_empty()),
            lastfm_base_url: env_or("LASTFM_BASE_URL", LASTFM_BASE_URL),
            session_secret,
            nc_base_url,
            nc_client_id: env("NC_CLIENT_ID")?,
            nc_client_secret: env("NC_CLIENT_SECRET")?,
            nc_redirect_uri: env("NC_REDIRECT_URI")?,
            dev_login_user,
        })
    }
}
