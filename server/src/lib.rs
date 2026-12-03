//! FashionablyQuick sync relay.
//!
//! A small server that devices sync through. It stores only what devices encrypted (sync
//! batches, key updates, photos, friend-share packages) and never holds a key that could open
//! them. It also serves the web app, gives the server operator an admin page, and lets 0.1.0
//! accounts download their closets once. See docs/server-api.yaml for the API.

pub mod admin;
pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod docker;
pub mod error;
pub mod migrate;
pub mod push;
pub mod ratelimit;
pub mod selfupdate;

use axum::Router;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use config::{Config, Mode};
use error::{ApiError, ApiResult};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tower_http::services::{ServeDir, ServeFile};

/// Counters for `/metrics`.
#[derive(Default)]
pub struct Metrics {
    /// Requests served.
    pub requests: AtomicU64,
    /// Sync messages stored.
    pub messages: AtomicU64,
    /// Web Push wake-ups accepted by push services.
    pub pushes: AtomicU64,
}

/// Shared server state.
pub struct AppState {
    /// Settings.
    pub cfg: Config,
    /// The relay database.
    pub db: db::Db,
    /// Rate limiter.
    pub limiter: ratelimit::RateLimiter,
    /// Counters.
    pub metrics: Metrics,
    /// Outgoing HTTPS (Web Push). Follows no redirects.
    pub http: reqwest::Client,
    /// A self-update is in progress: writes are refused so a rollback loses nothing.
    pub updating: std::sync::atomic::AtomicBool,
}

impl AppState {
    /// Opens the database and creates the operator account on first start.
    pub fn new(cfg: Config) -> Result<Arc<Self>, String> {
        let db = db::open(&cfg.data_dir)
            .map_err(|e| format!("opening {}: {e}", cfg.data_dir.display()))?;
        {
            let conn = db.lock().map_err(|_| "database lock".to_string())?;
            admin::bootstrap(&conn, &cfg)?;
        }
        Ok(Arc::new(AppState {
            cfg,
            db,
            limiter: Default::default(),
            metrics: Default::default(),
            updating: Default::default(),
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(10))
                .user_agent(concat!(
                    "FashionablyQuick-relay/",
                    env!("CARGO_PKG_VERSION")
                ))
                .build()
                .map_err(|e| format!("HTTP client: {e}"))?,
        }))
    }

    /// Runs database work off the async threads.
    pub async fn with_db<T: Send + 'static>(
        &self,
        f: impl FnOnce(&rusqlite::Connection) -> ApiResult<T> + Send + 'static,
    ) -> ApiResult<T> {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let conn = db
                .lock()
                .map_err(|_| ApiError::internal("database lock poisoned"))?;
            f(&conn)
        })
        .await
        .map_err(ApiError::internal)?
    }

    /// Whether a 0.1.0 closet volume is present to migrate from.
    pub fn legacy_available(&self) -> bool {
        self.cfg.data_dir.join("closet.sqlite").exists()
    }
}

async fn guard(State(s): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    s.metrics.requests.fetch_add(1, Ordering::Relaxed);
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
        .unwrap_or([127, 0, 0, 1].into());
    let fwd = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok());
    let ip = ratelimit::client_ip(peer, fwd, &s.cfg.trusted_proxies);
    let path = req.uri().path();
    let post = req.method() == axum::http::Method::POST;
    let (bucket, limit) = if path.starts_with("/v1/auth") || path == "/v1/register" {
        ("auth", 30)
    } else if post && (path == "/admin/login" || path == "/migrate" || path == "/admin/password") {
        ("login", 8)
    } else if path.starts_with("/v1/") {
        ("api", 1200)
    } else {
        ("web", 600)
    };
    if !s.limiter.allow(ip, bucket, limit) {
        return ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED",
            "Too many requests. Wait a minute and try again.",
        )
        .into_response();
    }
    // During a self-update nothing new is stored, so a rollback loses nothing.
    if s.updating.load(Ordering::SeqCst)
        && req.method() != axum::http::Method::GET
        && path.starts_with("/v1/")
        && path != "/v1/auth/challenge"
        && path != "/v1/auth/token"
    {
        let mut r = ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "UPDATING",
            "The server is updating. Try again in a minute.",
        )
        .into_response();
        r.headers_mut().insert(
            header::RETRY_AFTER,
            axum::http::HeaderValue::from_static("60"),
        );
        return r;
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert(
        "permissions-policy",
        HeaderValue::from_static(
            "camera=(self), microphone=(), geolocation=(), interest-cohort=()",
        ),
    );
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        // The web app runs WebAssembly and on-device image models; Inspiration loads images from
        // Wikimedia Commons and Openverse only after an explicit tap.
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data: blob: https://upload.wikimedia.org https://*.openverse.org https://live.staticflickr.com; \
                 connect-src 'self' https://commons.wikimedia.org https://api.openverse.org; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
            ),
        );
    }
    if s.cfg.mode == Mode::PrivateWeb {
        h.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    res
}

/// The full HTTP application.
pub fn app(state: Arc<AppState>) -> Router {
    let max = state.cfg.max_upload;
    let v1 = Router::new()
        .route("/info", get(api::info))
        .route("/auth/challenge", post(auth::challenge))
        .route("/auth/token", post(auth::sign_in))
        .route("/register", post(auth::register))
        .route("/devices", get(auth::list_devices).post(auth::add_device))
        .route("/devices/{id}", delete(auth::revoke_device))
        .route("/devices/{id}/public", get(auth::device_public))
        .route("/messages", get(api::get_messages).post(api::post_message))
        .route(
            "/blobs/{id}",
            get(api::get_blob)
                .put(api::put_blob)
                .delete(api::delete_blob),
        )
        .route("/mailbox", get(api::get_mailbox))
        .route(
            "/mailbox/{id}",
            post(api::post_mailbox).delete(api::delete_mailbox),
        )
        .route(
            "/shares/{id}",
            get(api::get_share)
                .put(api::put_share)
                .delete(api::delete_share),
        )
        .route("/usage", get(api::usage))
        .route("/push", put(push::subscribe).delete(push::unsubscribe))
        .layer(DefaultBodyLimit::max(max));
    let operator = Router::new()
        .route("/", get(admin::dashboard))
        .route("/login", get(admin::login_page).post(admin::login))
        .route("/logout", post(admin::logout))
        .route("/invites", post(admin::create_invite))
        .route("/invites/{hash}/revoke", post(admin::revoke_invite))
        .route("/collections/{id}/quota", post(admin::set_quota))
        .route("/collections/{id}/delete", post(admin::delete_collection))
        .route("/devices/{id}/revoke", post(admin::revoke_device))
        .route("/update/check", post(admin::check_update))
        .route("/update", post(admin::update_now))
        .route("/totp", get(admin::totp_page).post(admin::totp_enroll))
        .route(
            "/password",
            get(admin::password_page).post(admin::change_password),
        )
        .layer(DefaultBodyLimit::max(64 * 1024));
    let web_dir = state.cfg.web_dir.clone();
    let spa = ServeDir::new(&web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    Router::new()
        .nest("/v1", v1)
        .nest("/admin", operator)
        .route("/migrate", get(migrate::form).post(migrate::export))
        .route("/healthz", get(api::healthz))
        .route("/readyz", get(api::readyz))
        .route("/metrics", get(api::metrics))
        .fallback_service(spa)
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

#[cfg(test)]
mod tests;
