//! The server operator's page at `/admin`.
//!
//! The operator manages invite codes, storage quotas and devices, and sees how much encrypted
//! data each closet stores. There is nothing here that could read a closet: the server never
//! has the keys. Sign-in uses the operator password (Argon2id) and, once enrolled, a TOTP code.
//! Forms carry a CSRF token; the session cookie is HttpOnly, SameSite=Strict, and Secure behind
//! HTTPS.

use crate::AppState;
use crate::config::Mode;
use crate::db::{hash, now, token};
use crate::error::ApiError;
use axum::extract::{Form, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use base64::Engine as _;
use fq_core::crypto::passphrase::{self, KdfParams};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::sync::Arc;
use subtle::ConstantTimeEq;

const COOKIE: &str = "fq_operator";
const SESSION_MS: i64 = 12 * 60 * 60 * 1000;

/// Argon2id settings for the operator password: lighter than closet passphrases (64 MiB) because
/// the server may be small, and sign-in is rate limited.
fn kdf() -> KdfParams {
    KdfParams::accepted(64 * 1024, 3, 1).expect("valid parameters")
}

/// Hashes a password as `argon2id$<m>$<t>$<p>$<salt hex>$<key hex>`.
pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).expect("random");
    let p = kdf();
    let key = passphrase::derive_key(password, &salt, &p).expect("valid parameters");
    format!(
        "argon2id${}${}${}${}${}",
        p.memory_kib(),
        p.iterations(),
        p.parallelism(),
        hex::encode(salt),
        hex::encode(key.as_bytes())
    )
}

/// Checks a password against [`hash_password`] output.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 6 || parts[0] != "argon2id" {
        return false;
    }
    let (Ok(m), Ok(t), Ok(p)) = (parts[1].parse(), parts[2].parse(), parts[3].parse()) else {
        return false;
    };
    let (Ok(params), Ok(salt), Ok(want)) = (
        KdfParams::accepted(m, t, p),
        hex::decode(parts[4]),
        hex::decode(parts[5]),
    ) else {
        return false;
    };
    let Ok(salt): Result<[u8; 16], _> = salt.try_into() else {
        return false;
    };
    match passphrase::derive_key(password, &salt, &params) {
        Ok(k) => bool::from(k.as_bytes().as_slice().ct_eq(&want)),
        Err(_) => false,
    }
}

/// Creates the operator account on first start. Never changes an existing one.
pub fn bootstrap(conn: &Connection, cfg: &crate::config::Config) -> Result<(), String> {
    let exists: i64 = conn
        .query_row("SELECT COUNT(*) FROM operator", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Ok(());
    }
    let pw = &cfg.admin_password;
    if cfg.mode == Mode::PrivateWeb && !(12..=200).contains(&pw.chars().count()) {
        return Err(
            "A new private-web server needs ADMIN_PASSWORD with 12 to 200 characters.".into(),
        );
    }
    if pw.is_empty() {
        return Err("ADMIN_PASSWORD is empty.".into());
    }
    conn.execute(
        "INSERT INTO operator(id, username, password) VALUES(1, ?, ?)",
        params![cfg.admin_username, hash_password(pw)],
    )
    .map_err(|e| e.to_string())?;
    tracing::info!(
        "created the server operator account \"{}\"",
        cfg.admin_username
    );
    Ok(())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn page(title: &str, body: &str) -> Html<String> {
    Html(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{t} · FashionablyQuick server</title><style>
:root{{color-scheme:light dark;font-family:system-ui,-apple-system,"Segoe UI",sans-serif}}body{{max-width:960px;margin:0 auto;padding:1.5rem;line-height:1.5}}
table{{border-collapse:collapse;width:100%;margin:.5rem 0 1.5rem}}th,td{{text-align:left;padding:.4rem .5rem;border-bottom:1px solid #8884}}
form.inline{{display:inline}}input,button{{font:inherit;padding:.35rem .6rem;min-height:2.25rem}}button{{cursor:pointer}}
pre.copy{{user-select:all;padding:.75rem 1rem;background:#8881;overflow:auto}}.muted{{opacity:.8}}.note{{padding:.75rem 1rem;border-left:4px solid #8888;background:#8881;margin:1rem 0}}code{{font-size:1.05em}}label{{display:block;margin:.5rem 0}}
:focus-visible{{outline:3px solid #4c8dff;outline-offset:2px}}</style></head><body><main><h1>{t}</h1>{body}</main></body></html>"#,
        t = esc(title)
    ))
}

struct Session {
    csrf: String,
}

fn cookie_value(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(&format!("{COOKIE}="))
                .map(str::to_owned)
        })
}

async fn session(s: &Arc<AppState>, headers: &HeaderMap) -> Option<Session> {
    let t = cookie_value(headers)?;
    s.with_db(move |c| {
        Ok(c.query_row(
            "SELECT csrf FROM operator_sessions WHERE token_hash = ? AND expires > ?",
            params![hash(&t), now()],
            |r| Ok(Session { csrf: r.get(0)? }),
        )
        .optional()?)
    })
    .await
    .ok()
    .flatten()
}

fn same_origin(s: &AppState, headers: &HeaderMap) -> bool {
    match (
        headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()),
        &s.cfg.origin,
    ) {
        (None, _) => true, // non-browser clients and same-origin navigations without Origin
        (Some(o), Some(want)) => o == want,
        (Some(o), None) => {
            o.starts_with("http://localhost")
                || o.starts_with("http://127.0.0.1")
                || o.starts_with("http://[::1]")
        }
    }
}

/// Checks the session, CSRF token and origin of a form post.
async fn authorize(s: &Arc<AppState>, headers: &HeaderMap, csrf: &str) -> Result<(), Response> {
    if !same_origin(s, headers) {
        return Err((StatusCode::FORBIDDEN, "Cross-origin request refused.").into_response());
    }
    match session(s, headers).await {
        Some(sess) if bool::from(sess.csrf.as_bytes().ct_eq(csrf.as_bytes())) => Ok(()),
        Some(_) => {
            Err((StatusCode::FORBIDDEN, "The form expired. Reload the page.").into_response())
        }
        None => Err(Redirect::to("/admin/login").into_response()),
    }
}

fn mb(bytes: i64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// `GET /admin`
pub async fn dashboard(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(sess) = session(&s, &headers).await else {
        return Redirect::to("/admin/login").into_response();
    };
    let data = s
        .with_db(|c| {
            let mut stmt = c.prepare(
                "SELECT c.id, c.label, c.used, c.quota, c.created,
                        (SELECT COUNT(*) FROM devices d WHERE d.collection = c.id AND d.revoked = 0)
                 FROM collections c ORDER BY c.created",
            )?;
            let cols: Vec<(String, String, i64, i64, i64, i64)> =
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
            let mut stmt = c.prepare("SELECT id, collection, created, last_seen, revoked FROM devices ORDER BY collection, created")?;
            let devs: Vec<(String, String, i64, i64, bool)> =
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
            let mut stmt = c.prepare("SELECT code_hash, label, quota, expires, used_by, revoked FROM invites ORDER BY created DESC LIMIT 100")?;
            let invs: Vec<(String, String, i64, i64, Option<String>, bool)> =
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
            let totp: bool = c.query_row("SELECT totp_secret IS NOT NULL FROM operator WHERE id = 1", [], |r| r.get(0))?;
            Ok((cols, devs, invs, totp))
        })
        .await;
    let Ok((cols, devs, invs, totp)) = data else {
        return ApiError::internal("dashboard").into_response();
    };
    let csrf = esc(&sess.csrf);
    let mut body = String::new();
    body.push_str(r#"<p class="note">You manage invites, storage and devices. Closets are end-to-end encrypted: this page shows sizes and devices, never their contents.</p>"#);
    if !totp {
        body.push_str(r#"<p class="note"><strong>Protect this page:</strong> <a href="/admin/totp">set up an authenticator app</a>.</p>"#);
    }
    if s.legacy_available() {
        body.push_str(r#"<p class="note">A 0.1.0 closet volume was found. Its people can download their closets at <a href="/migrate">/migrate</a> and restore them in the new app.</p>"#);
    }
    body.push_str(&format!(
        r#"<h2>Invite someone</h2><form method="post" action="/admin/invites"><input type="hidden" name="csrf" value="{csrf}">
<label>For (a note for you) <input name="label" maxlength="80" required></label>
<label>Storage, MB <input name="quota_mb" type="number" min="16" max="1048576" value="{q}"></label>
<label>Valid for, days <input name="days" type="number" min="1" max="365" value="14"></label>
<button>Create invite code</button></form>"#,
        q = s.cfg.default_quota / 1_048_576
    ));
    body.push_str("<h2>Invites</h2><table><tr><th>For</th><th>Storage</th><th>Expires</th><th>Status</th><th></th></tr>");
    for (h, label, quota, expires, used, revoked) in &invs {
        let status = if *revoked {
            "revoked".to_string()
        } else if let Some(u) = used {
            format!("used ({})", esc(&u[..8.min(u.len())]))
        } else if *expires < now() {
            "expired".into()
        } else {
            "open".into()
        };
        let action = if used.is_none() && !revoked {
            format!(
                r#"<form class="inline" method="post" action="/admin/invites/{h}/revoke"><input type="hidden" name="csrf" value="{csrf}"><button>Revoke</button></form>"#,
                h = esc(h)
            )
        } else {
            String::new()
        };
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{status}</td><td>{action}</td></tr>",
            esc(label),
            mb(*quota),
            date(*expires)
        ));
    }
    body.push_str("</table><h2>Closets</h2><table><tr><th>Closet</th><th>Devices</th><th>Stored</th><th>Quota</th><th></th></tr>");
    for (id, label, used, quota, _, ndev) in &cols {
        body.push_str(&format!(
            r#"<tr><td><code>{short}</code> {label}</td><td>{ndev}</td><td>{used}</td><td>
<form class="inline" method="post" action="/admin/collections/{id}/quota"><input type="hidden" name="csrf" value="{csrf}">
<input name="quota_mb" type="number" min="16" max="1048576" value="{qmb}" aria-label="Quota in MB for {short}"> <button>Set</button></form></td><td>
<form class="inline" method="post" action="/admin/collections/{id}/delete" onsubmit="return confirm('Delete this closet\'s encrypted data from the server? Its devices keep their own copies.')">
<input type="hidden" name="csrf" value="{csrf}"><button>Remove from server</button></form></td></tr>"#,
            short = esc(&id[..8]),
            id = esc(id),
            label = esc(label),
            used = mb(*used),
            qmb = quota / 1_048_576,
        ));
    }
    body.push_str("</table><h2>Devices</h2><table><tr><th>Device</th><th>Closet</th><th>Last seen</th><th>Status</th><th></th></tr>");
    for (id, col, _, seen, revoked) in &devs {
        let action = if *revoked {
            String::new()
        } else {
            format!(
                r#"<form class="inline" method="post" action="/admin/devices/{id}/revoke"><input type="hidden" name="csrf" value="{csrf}"><button>Revoke</button></form>"#,
                id = esc(id)
            )
        };
        body.push_str(&format!(
            "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td><td>{}</td><td>{action}</td></tr>",
            esc(id),
            esc(&col[..8]),
            if *seen == 0 { "never".into() } else { date(*seen) },
            if *revoked { "revoked" } else { "active" }
        ));
    }
    body.push_str(&format!(
        "</table><h2>Server</h2><p>Version {}.</p>",
        esc(fq_core::VERSION)
    ));
    body.push_str(&update_section(&s, &csrf));
    body.push_str(&format!(
        r#"<p><a href="/admin/totp">Authenticator</a> · <a href="/admin/password">Change password</a></p>
<form method="post" action="/admin/logout"><input type="hidden" name="csrf" value="{csrf}"><button>Sign out</button></form>"#
    ));
    page("Server operator", &body).into_response()
}

fn date(ms: i64) -> String {
    // Days since epoch to a civil date (UTC), without a date library.
    let days = ms.div_euclid(86_400_000);
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `GET /admin/login`
pub async fn login_page() -> Html<String> {
    page(
        "Sign in",
        r#"<form method="post" action="/admin/login"><label>Username <input name="username" autocomplete="username" required></label>
<label>Password <input name="password" type="password" autocomplete="current-password" required></label>
<label>Authenticator code (if set up) <input name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="6"></label>
<button>Sign in</button></form>"#,
    )
}

/// The sign-in form.
#[derive(Deserialize)]
pub struct Login {
    username: String,
    password: String,
    #[serde(default)]
    code: String,
}

fn check_totp(c: &Connection, code: &str) -> Result<bool, ApiError> {
    let (secret, last): (Option<String>, Option<i64>) = c.query_row(
        "SELECT totp_secret, totp_last FROM operator WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let Some(secret) = secret else {
        return Ok(true);
    };
    let Some(step) = totp_step(&secret, code) else {
        return Ok(false);
    };
    if last.is_some_and(|l| step as i64 <= l) {
        return Ok(false); // each code works once
    }
    c.execute(
        "UPDATE operator SET totp_last = ? WHERE id = 1",
        [step as i64],
    )?;
    Ok(true)
}

fn totp(secret_b32: &str) -> Option<totp_rs::Totp> {
    let raw = data_encoding_base32(secret_b32)?;
    totp_rs::Builder::new().with_secret(raw).build().ok()
}

fn totp_step(secret_b32: &str, code: &str) -> Option<u64> {
    let t = totp(secret_b32)?;
    let now = (now() / 1000) as u64;
    t.check(code.trim(), now)
}

/// Decodes RFC 4648 base32 (no padding), as authenticator apps use.
fn data_encoding_base32(s: &str) -> Option<Vec<u8>> {
    const A: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for ch in s.bytes().filter(|b| *b != b'=') {
        let v = A.iter().position(|a| *a == ch.to_ascii_uppercase())? as u32;
        bits = (bits << 5) | v;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    Some(out)
}

fn base32(b: &[u8]) -> String {
    const A: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let (mut bits, mut n) = (0u32, 0);
    for byte in b {
        bits = (bits << 8) | u32::from(*byte);
        n += 8;
        while n >= 5 {
            n -= 5;
            out.push(A[((bits >> n) & 31) as usize] as char);
        }
        bits &= (1 << n) - 1;
    }
    if n > 0 {
        out.push(A[((bits << (5 - n)) & 31) as usize] as char);
    }
    out
}

/// `POST /admin/login`
pub async fn login(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<Login>,
) -> Response {
    if !same_origin(&s, &headers) {
        return (StatusCode::FORBIDDEN, "Cross-origin request refused.").into_response();
    }
    let secure = s.cfg.secure_cookies();
    let result = s
        .with_db(move |c| {
            let (user, pw): (String, String) = c.query_row(
                "SELECT username, password FROM operator WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let ok_user = bool::from(
                user.as_bytes()
                    .ct_eq(f.username.trim().to_lowercase().as_bytes()),
            );
            let ok_pw = verify_password(&f.password, &pw);
            if !(ok_user && ok_pw) || !check_totp(c, &f.code)? {
                return Ok(None);
            }
            let t = token();
            let csrf = token();
            c.execute(
                "INSERT INTO operator_sessions(token_hash, csrf, expires) VALUES(?, ?, ?)",
                params![hash(&t), csrf, now() + SESSION_MS],
            )?;
            Ok(Some(t))
        })
        .await;
    match result {
        Ok(Some(t)) => {
            let cookie = format!("{COOKIE}={t}; Path=/admin; HttpOnly; SameSite=Strict; Max-Age=43200{}", if secure { "; Secure" } else { "" });
            ([(header::SET_COOKIE, cookie)], Redirect::to("/admin")).into_response()
        }
        Ok(None) => (StatusCode::UNAUTHORIZED, page("Sign in", r#"<p class="note">Check the username, password and code.</p><p><a href="/admin/login">Try again</a></p>"#)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// A form that only carries the CSRF token.
#[derive(Deserialize)]
pub struct CsrfForm {
    csrf: String,
}

/// `POST /admin/logout`
pub async fn logout(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    if let Some(t) = cookie_value(&headers) {
        let _ = s
            .with_db(move |c| {
                Ok(c.execute(
                    "DELETE FROM operator_sessions WHERE token_hash = ?",
                    [hash(&t)],
                )?)
            })
            .await;
    }
    (
        [(
            header::SET_COOKIE,
            format!("{COOKIE}=; Path=/admin; Max-Age=0"),
        )],
        Redirect::to("/admin/login"),
    )
        .into_response()
}

/// New invite.
#[derive(Deserialize)]
pub struct NewInvite {
    csrf: String,
    label: String,
    quota_mb: Option<i64>,
    days: Option<i64>,
}

/// `POST /admin/invites`
pub async fn create_invite(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<NewInvite>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    let code = invite_code();
    let quota = f
        .quota_mb
        .unwrap_or((s.cfg.default_quota / 1_048_576) as i64)
        .clamp(16, 1_048_576)
        * 1_048_576;
    let days = f.days.unwrap_or(14).clamp(1, 365);
    let label: String = f.label.trim().chars().take(80).collect();
    let h = hash(&code);
    let r = s
        .with_db(move |c| {
            Ok(c.execute(
                "INSERT INTO invites(code_hash, label, quota, created, expires) VALUES(?, ?, ?, ?, ?)",
                params![h, label, quota, now(), now() + days * 86_400_000],
            )?)
        })
        .await;
    if let Err(e) = r {
        return e.into_response();
    }
    page(
        "Invite code",
        &format!(
            r#"<p>Give this code to the person you're inviting. It's shown only once and works once.</p><p><code style="font-size:1.5rem">{}</code></p><p><a href="/admin">Back</a></p>"#,
            esc(&code)
        ),
    )
    .into_response()
}

/// A readable invite code: four groups of four from an alphabet without look-alikes (80 bits).
pub fn invite_code() -> String {
    const A: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut b = [0u8; 20];
    getrandom::fill(&mut b).expect("random");
    let chars: Vec<char> = b
        .iter()
        .map(|x| A[(*x as usize) % A.len()] as char)
        .collect();
    chars
        .chunks(5)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

/// `POST /admin/invites/{hash}/revoke`
pub async fn revoke_invite(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(h): Path<String>,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    let _ = s
        .with_db(move |c| Ok(c.execute("UPDATE invites SET revoked = 1 WHERE code_hash = ?", [h])?))
        .await;
    Redirect::to("/admin").into_response()
}

/// New quota.
#[derive(Deserialize)]
pub struct Quota {
    csrf: String,
    quota_mb: i64,
}

/// `POST /admin/collections/{id}/quota`
pub async fn set_quota(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(f): Form<Quota>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    let q = f.quota_mb.clamp(16, 1_048_576) * 1_048_576;
    let _ = s
        .with_db(move |c| {
            Ok(c.execute(
                "UPDATE collections SET quota = ? WHERE id = ?",
                params![q, id],
            )?)
        })
        .await;
    Redirect::to("/admin").into_response()
}

/// `POST /admin/collections/{id}/delete`
pub async fn delete_collection(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    if uuid::Uuid::parse_str(&id).is_err() {
        return ApiError::not_found().into_response();
    }
    let dir = s.cfg.data_dir.join("blobs").join(&id);
    let _ = s
        .with_db(move |c| {
            c.execute("DELETE FROM collections WHERE id = ?", [&id])?;
            let _ = std::fs::remove_dir_all(dir);
            Ok(())
        })
        .await;
    Redirect::to("/admin").into_response()
}

/// `POST /admin/devices/{id}/revoke`
pub async fn revoke_device(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    let _ = s
        .with_db(move |c| {
            c.execute("UPDATE devices SET revoked = 1 WHERE id = ?", [&id])?;
            c.execute("DELETE FROM tokens WHERE device = ?", [&id])?;
            Ok(())
        })
        .await;
    Redirect::to("/admin").into_response()
}

/// `GET /admin/totp`: shows a new secret to enroll (not saved until a code confirms it).
pub async fn totp_page(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(sess) = session(&s, &headers).await else {
        return Redirect::to("/admin/login").into_response();
    };
    let mut raw = [0u8; 20];
    getrandom::fill(&mut raw).expect("random");
    let secret = base32(&raw);
    let user = s.cfg.admin_username.clone();
    let uri = format!(
        "otpauth://totp/FashionablyQuick%20server:{}?secret={secret}&issuer=FashionablyQuick%20server",
        esc(&user)
    );
    let svg = qrcode::QrCode::new(uri.as_bytes())
        .map(|q| {
            q.render::<qrcode::render::svg::Color<'_>>()
                .min_dimensions(200, 200)
                .build()
        })
        .unwrap_or_default();
    let img = format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    );
    page(
        "Authenticator",
        &format!(
            r#"<p>Scan this with an authenticator app, or enter the key by hand, then type the code it shows. Signing in will then need a code.</p>
<p><img src="{img}" width="200" height="200" alt="QR code for the authenticator key"></p><p>Key: <code>{secret}</code></p>
<form method="post" action="/admin/totp"><input type="hidden" name="csrf" value="{csrf}"><input type="hidden" name="secret" value="{secret}">
<label>Code <input name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" required></label><button>Turn on</button></form>
<p><a href="/admin">Back</a></p>"#,
            csrf = esc(&sess.csrf)
        ),
    )
    .into_response()
}

/// Enrolling an authenticator.
#[derive(Deserialize)]
pub struct Enroll {
    csrf: String,
    secret: String,
    code: String,
}

/// `POST /admin/totp`
pub async fn totp_enroll(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<Enroll>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    let Some(step) = totp_step(&f.secret, &f.code) else {
        return (StatusCode::BAD_REQUEST, page("Authenticator", r#"<p class="note">That code didn't match. <a href="/admin/totp">Start again</a>.</p>"#)).into_response();
    };
    let secret = f.secret;
    let _ = s
        .with_db(move |c| {
            Ok(c.execute(
                "UPDATE operator SET totp_secret = ?, totp_last = ? WHERE id = 1",
                params![secret, step as i64],
            )?)
        })
        .await;
    Redirect::to("/admin").into_response()
}

/// `GET /admin/password`
pub async fn password_page(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(sess) = session(&s, &headers).await else {
        return Redirect::to("/admin/login").into_response();
    };
    page(
        "Change password",
        &format!(
            r#"<form method="post" action="/admin/password"><input type="hidden" name="csrf" value="{csrf}">
<label>Current password <input name="current" type="password" autocomplete="current-password" required></label>
<label>New password (12 to 200 characters) <input name="new" type="password" autocomplete="new-password" minlength="12" maxlength="200" required></label>
<button>Change</button></form><p><a href="/admin">Back</a></p>"#,
            csrf = esc(&sess.csrf)
        ),
    )
    .into_response()
}

/// Changing the operator password.
#[derive(Deserialize)]
pub struct ChangePassword {
    csrf: String,
    current: String,
    new: String,
}

/// `POST /admin/password`: changes the password and signs out every session.
pub async fn change_password(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<ChangePassword>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    if !(12..=200).contains(&f.new.chars().count()) {
        return (StatusCode::BAD_REQUEST, page("Change password", r#"<p class="note">Use 12 to 200 characters. <a href="/admin/password">Try again</a>.</p>"#)).into_response();
    }
    let done = s
        .with_db(move |c| {
            let pw: String =
                c.query_row("SELECT password FROM operator WHERE id = 1", [], |r| {
                    r.get(0)
                })?;
            if !verify_password(&f.current, &pw) {
                return Ok(false);
            }
            c.execute(
                "UPDATE operator SET password = ? WHERE id = 1",
                [hash_password(&f.new)],
            )?;
            c.execute("DELETE FROM operator_sessions", [])?;
            Ok(true)
        })
        .await;
    match done {
        Ok(true) => Redirect::to("/admin/login").into_response(),
        Ok(false) => (StatusCode::UNAUTHORIZED, page("Change password", r#"<p class="note">The current password is wrong. <a href="/admin/password">Try again</a>.</p>"#)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// The operator page's update controls: the copyable commands always, and with
/// `SELF_UPDATE=on` plus the Docker socket, Check for updates and Update now.
fn update_section(s: &AppState, csrf: &str) -> String {
    let mut out = String::from(
        r#"<h3>Updating</h3><p>Where the compose file is, run (click to select):</p>
<pre class="copy" tabindex="0" aria-label="Update commands">docker compose pull
docker compose up -d</pre>"#,
    );
    if let Some(st) = crate::selfupdate::read_status(&s.cfg.data_dir) {
        out.push_str(&format!(
            r#"<p class="note" role="status">Last update ({}): {}</p>"#,
            date(st["at"].as_i64().unwrap_or(0)),
            esc(st["message"].as_str().unwrap_or(""))
        ));
    }
    let socket = std::path::Path::new(&s.cfg.docker_socket).exists();
    if s.cfg.self_update && socket {
        out.push_str(&format!(
            r#"<p>Or update from here: the server pulls its image, keeps a copy of its database, and replaces its container. If the new version doesn't start, the previous one comes back.</p>
<form class="inline" method="post" action="/admin/update/check"><input type="hidden" name="csrf" value="{csrf}"><button>Check for updates</button></form>
<form class="inline" method="post" action="/admin/update" onsubmit="return confirm('Update the server now? Sync pauses for about a minute.')"><input type="hidden" name="csrf" value="{csrf}"><button>Update now</button></form>"#
        ));
    } else if s.cfg.self_update {
        out.push_str(&format!(
            "<p class=\"note\">Self-update is on, but the Docker socket isn't mounted at <code>{}</code>.</p>",
            esc(&s.cfg.docker_socket.display().to_string())
        ));
    } else {
        out.push_str(r#"<p class="muted">To update from this page, set <code>SELF_UPDATE=on</code> and mount the Docker socket (see the self-hosting guide). That gives this server control of Docker on its host, so it's off unless you choose it.</p>"#);
    }
    out
}

fn update_result(title: &str, msg: &str) -> Response {
    page(
        title,
        &format!(
            r#"<p role="status">{}</p><p><a href="/admin">Back to the operator page</a></p>"#,
            esc(msg)
        ),
    )
    .into_response()
}

/// `POST /admin/update/check`
pub async fn check_update(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    use crate::selfupdate::Outcome;
    match crate::selfupdate::check(&s).await {
        Ok(Outcome::Available) => update_result(
            "Update available",
            "A newer image is available. Choose Update now on the operator page.",
        ),
        Ok(_) => update_result("Up to date", "This server runs the newest image."),
        Err(e) => update_result("Couldn't check", &e.to_string()),
    }
}

/// `POST /admin/update`
pub async fn update_now(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<CsrfForm>,
) -> Response {
    if let Err(r) = authorize(&s, &headers, &f.csrf).await {
        return r;
    }
    use crate::selfupdate::Outcome;
    match crate::selfupdate::update_now(&s).await {
        Ok(Outcome::Started) => update_result(
            "Updating",
            "Installing the new version. Reload this page in about a minute; if the new version doesn't start, the previous one comes back.",
        ),
        Ok(_) => update_result("Up to date", "This server already runs the newest image."),
        Err(e) => update_result("Couldn't update", &e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_hash_and_verify() {
        let h = hash_password("correct horse battery");
        assert!(verify_password("correct horse battery", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("correct horse battery", "plain"));
        assert_ne!(h, hash_password("correct horse battery"), "salted");
    }

    #[test]
    fn base32_round_trips_and_totp_checks() {
        let raw = b"12345678901234567890";
        assert_eq!(base32(raw), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            data_encoding_base32("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
            raw
        );
        // RFC 6238 appendix B, SHA-1, T = 59 s: 94287082 (8 digits); with 6 digits: 287082.
        let t = totp("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        assert_eq!(t.check("287082", 59), Some(1));
        assert_eq!(t.check("000000", 59), None);
    }

    #[test]
    fn invite_codes_are_readable() {
        let c = invite_code();
        assert_eq!(c.len(), 23);
        assert_eq!(c.split('-').count(), 4);
        assert_ne!(c, invite_code());
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_800_000_000_000), "2027-01-15");
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(
            esc("<script>\"x\"&'"),
            "&lt;script&gt;&quot;x&quot;&amp;&#39;"
        );
    }
}
