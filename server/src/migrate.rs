//! One-time move from the 0.1.0 server.
//!
//! When `DATA_DIR` still holds the 0.1.0 `closet.sqlite` and `media/` (the `closet` volume), each
//! 0.1.0 account can sign in at `/migrate` with its old username and password (and authenticator
//! or recovery code, if it had one) and download its closet as an encrypted backup file,
//! protected by a new passphrase it chooses. The new app restores it (Settings > Backups) and
//! re-encrypts it on the device. The old files are only read, never changed; the operator can
//! delete them once everyone has moved.

use crate::AppState;
use crate::db::now;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use fq_core::backup::{self, SlotKey};
use fq_core::crypto::passphrase::{self, KdfParams};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Deserialize;
use std::sync::Arc;
use subtle::ConstantTimeEq;

fn page(body: &str) -> Html<String> {
    Html(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Move your closet · FashionablyQuick</title><style>:root{{color-scheme:light dark;font-family:system-ui,-apple-system,"Segoe UI",sans-serif}}
body{{max-width:640px;margin:0 auto;padding:1.5rem;line-height:1.5}}label{{display:block;margin:.75rem 0}}input,button{{font:inherit;padding:.4rem .6rem;min-height:2.25rem;width:100%;box-sizing:border-box}}
button{{cursor:pointer;margin-top:.5rem}}.note{{padding:.75rem 1rem;border-left:4px solid #8888;background:#8881}}:focus-visible{{outline:3px solid #4c8dff;outline-offset:2px}}</style></head>
<body><main><h1>Move your closet to the new app</h1>{body}</main></body></html>"#
    ))
}

/// `GET /migrate`
pub async fn form(State(s): State<Arc<AppState>>) -> Response {
    if !s.legacy_available() {
        return (
            StatusCode::NOT_FOUND,
            page(r#"<p>There's no 0.1.0 closet on this server.</p>"#),
        )
            .into_response();
    }
    page(
        r#"<p>Sign in with your old FashionablyQuick account to download your closet (items, photos, outfits, wear history, measurements and preferences) as an encrypted file. Then open the new app and choose <strong>Settings → Backups → Restore</strong>.</p>
<form method="post" action="/migrate">
<label>Old username <input name="username" autocomplete="username" required></label>
<label>Old password <input name="password" type="password" autocomplete="current-password" required></label>
<label>Authenticator or recovery code (only if your old account used one) <input name="code" autocomplete="one-time-code"></label>
<label>New passphrase for the file (you'll need it to restore) <input name="passphrase" type="password" autocomplete="new-password" minlength="12" required></label>
<label>Repeat the new passphrase <input name="repeat" type="password" autocomplete="new-password" minlength="12" required></label>
<button>Download my closet</button></form>
<p class="note">Your old password is checked here and isn't stored or sent anywhere. The file is encrypted with your new passphrase before it leaves the server.</p>"#,
    )
    .into_response()
}

/// The migration form.
#[derive(Deserialize)]
pub struct MigrateForm {
    username: String,
    password: String,
    #[serde(default)]
    code: String,
    passphrase: String,
    repeat: String,
}

struct LegacyAccount {
    id: String,
    username: String,
    salt: String,
    hash: String,
    totp: Option<serde_json::Value>,
}

fn legacy_account(conn: &Connection, username: &str) -> Option<LegacyAccount> {
    let value: String = conn
        .query_row(
            "SELECT value FROM accounts WHERE username = ?",
            [username.trim().to_lowercase()],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()?;
    let v: serde_json::Value = serde_json::from_str(&value).ok()?;
    Some(LegacyAccount {
        id: v.get("id")?.as_str()?.to_owned(),
        username: v.get("username")?.as_str()?.to_owned(),
        salt: v.get("salt")?.as_str()?.to_owned(),
        hash: v.get("passwordHash")?.as_str()?.to_owned(),
        totp: v.get("totp").filter(|t| !t.is_null()).cloned(),
    })
}

/// Checks a password the way 0.1.0 stored it: Node's `scrypt(password, salt, 64)` with its
/// defaults (N = 16384, r = 8, p = 1), the salt being the hex string's bytes.
pub fn legacy_password_ok(password: &str, salt: &str, hash_hex: &str) -> bool {
    let Ok(want) = hex::decode(hash_hex) else {
        return false;
    };
    if want.len() != 64 || password.len() > 200 {
        return false;
    }
    let mut out = [0u8; 64];
    let Ok(params) = scrypt::Params::new(14, 8, 1) else {
        return false;
    };
    if scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut out).is_err() {
        return false;
    }
    bool::from(out.as_slice().ct_eq(&want))
}

fn base32_decode(s: &str) -> Option<Vec<u8>> {
    const A: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut bits, mut n, mut out) = (0u32, 0, Vec::new());
    for ch in s.bytes().filter(|b| *b != b'=' && *b != b' ') {
        bits = (bits << 5) | A.iter().position(|a| *a == ch.to_ascii_uppercase())? as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    Some(out)
}

/// Checks the second factor of a 0.1.0 account: a current authenticator code (SHA-1, 6 digits,
/// 30 s, one step either side) or an unused recovery code. Returns a value to record so the
/// same code can't be used twice here.
fn legacy_factor(totp: &serde_json::Value, code: &str) -> Option<String> {
    let code = code.trim();
    if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
        let secret = base32_decode(totp.get("secret")?.as_str()?)?;
        let t = totp_rs::Builder::new().with_secret(secret).build().ok()?;
        let step = t.check(code, (now() / 1000) as u64)?;
        let last = totp
            .get("lastCounter")
            .and_then(|v| v.as_i64())
            .unwrap_or(-1);
        if step as i64 <= last {
            return None;
        }
        return Some(format!("totp:{step}"));
    }
    let normalized: String = code
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let h = crate::db::hash(&normalized);
    let hashes = totp.get("recoveryHashes")?.as_array()?;
    hashes
        .iter()
        .any(|v| v.as_str() == Some(h.as_str()))
        .then(|| format!("recovery:{h}"))
}

fn refuse(msg: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        page(&format!(
            r#"<p class="note">{msg}</p><p><a href="/migrate">Try again</a></p>"#
        )),
    )
        .into_response()
}

/// `POST /migrate`
pub async fn export(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<MigrateForm>,
) -> Response {
    if !s.legacy_available() {
        return (StatusCode::NOT_FOUND, "No 0.1.0 closet here.").into_response();
    }
    if let (Some(o), Some(want)) = (
        headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()),
        &s.cfg.origin,
    ) && o != want
    {
        return (StatusCode::FORBIDDEN, "Cross-origin request refused.").into_response();
    }
    if f.passphrase != f.repeat {
        return (StatusCode::BAD_REQUEST, page(r#"<p class="note">The two passphrases don't match. <a href="/migrate">Try again</a>.</p>"#)).into_response();
    }
    let strength = passphrase::strength(&f.passphrase, &[f.username.as_str(), "fashionablyquick"]);
    if !strength.acceptable || f.passphrase.chars().count() < 12 {
        let hint = strength
            .warning
            .or_else(|| strength.suggestions.first().cloned())
            .unwrap_or_else(|| "Use a few unrelated words.".into());
        return (StatusCode::BAD_REQUEST, page(&format!(r#"<p class="note">Choose a stronger passphrase (at least 12 characters). {}</p><p><a href="/migrate">Try again</a></p>"#, html_escape(&hint)))).into_response();
    }
    let dir = s.cfg.data_dir.clone();
    let db = s.db.clone();
    let result =
        tokio::task::spawn_blocking(move || -> Result<Option<(String, Vec<u8>)>, String> {
            let conn = Connection::open_with_flags(
                dir.join("closet.sqlite"),
                OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(|e| e.to_string())?;
            let Some(acc) = legacy_account(&conn, &f.username) else {
                // Spend about the same time as a real check, so usernames can't be probed.
                let _ = legacy_password_ok(&f.password, "0000", &"00".repeat(64));
                return Ok(None);
            };
            if !legacy_password_ok(&f.password, &acc.salt, &acc.hash) {
                return Ok(None);
            }
            if let Some(totp) = &acc.totp {
                let Some(used) = legacy_factor(totp, &f.code) else {
                    return Ok(None);
                };
                let c = db.lock().map_err(|_| "lock".to_string())?;
                let fresh = c
                    .execute(
                        "INSERT OR IGNORE INTO migration_codes(account, code) VALUES(?, ?)",
                        params![acc.id, used],
                    )
                    .map_err(|e| e.to_string())?;
                if fresh == 0 {
                    return Ok(None); // already used here
                }
            }
            drop(conn);
            let accounts = fq_core::import::legacy_sqlite::read(&dir).map_err(|e| e.to_string())?;
            let mine = accounts
                .into_iter()
                .find(|a| a.owner_id.as_deref() == Some(acc.id.as_str()))
                .map(|a| a.snapshot)
                .unwrap_or_default();
            let bytes = backup::seal(
                &mine,
                &[SlotKey::Passphrase(&f.passphrase, KdfParams::recommended())],
                now() as u64,
            )
            .map_err(|e| e.to_string())?;
            Ok(Some((acc.username, bytes)))
        })
        .await;
    match result {
        Ok(Ok(Some((user, bytes)))) => {
            tracing::info!("0.1.0 account \"{user}\" downloaded its closet");
            let safe: String = user
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .take(40)
                .collect();
            (
                [
                    (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"fashionablyquick-{safe}.fqbackup\""),
                    ),
                    (header::CACHE_CONTROL, "no-store".to_string()),
                ],
                bytes,
            )
                .into_response()
        }
        Ok(Ok(None)) => refuse("Check your old username, password and code."),
        Ok(Err(e)) => crate::error::ApiError::internal(e).into_response(),
        Err(e) => crate::error::ApiError::internal(e).into_response(),
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn node_scrypt_hashes_verify() {
        // Made with Node: crypto.scryptSync("a secure password here", "c0ffee", 64).toString("hex")
        let salt = "c0ffee";
        let want = NODE_HASH;
        assert!(legacy_password_ok("a secure password here", salt, want));
        assert!(!legacy_password_ok("wrong password", salt, want));
        assert!(!legacy_password_ok("a secure password here", "other", want));
    }

    pub const NODE_HASH: &str = "42c5cd0b7e7443c591bbc70c4bb2c5da4701a8b0cdcb8b2259b2a5c1c9bda06f6fcdba9d6eb924c1f1afc820ac309061b91c62ef4efd6af86bf133c5d658b88f";
}
