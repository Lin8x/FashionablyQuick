//! Web Push wake-ups.
//!
//! A device can leave a push subscription (just the endpoint URL its browser or UnifiedPush
//! distributor gave it). When something arrives for that device (a sync batch or key update from
//! another of its closet's devices, or a mailbox message), the relay sends the endpoint an
//! **empty** push: no payload, so the push service learns only that "something happened", never
//! what. The app then syncs and decides what to show.
//!
//! Pushes are signed with the relay's VAPID key (RFC 8292, ES256 via the RustCrypto `p256`
//! crate). The key is made on first start and kept in the relay database. Endpoints must be HTTPS
//! on a known push service (or a host in `PUSH_HOSTS`), redirects aren't followed, and a device
//! gets at most one push a minute.

use crate::error::{ApiError, ApiResult};
use crate::{AppState, auth::AuthDevice, db::now};
use axum::{Json, extract::State, http::StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::sync::Arc;

/// Push services browsers and Android use. A leading dot matches any subdomain.
pub const DEFAULT_HOSTS: &[&str] = &[
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    ".push.services.mozilla.com",
    ".notify.windows.com",
    "web.push.apple.com",
    ".push.apple.com",
];
/// Longest accepted endpoint URL.
pub const MAX_ENDPOINT: usize = 1024;
/// Least time between two pushes to one device, in milliseconds.
pub const MIN_INTERVAL_MS: i64 = 60_000;

/// The relay's VAPID key, created on first use.
pub fn vapid_key(c: &Connection) -> Result<SigningKey, rusqlite::Error> {
    if let Some(b) = c
        .query_row("SELECT value FROM settings WHERE key = 'vapid'", [], |r| {
            r.get::<_, Vec<u8>>(0)
        })
        .optional()?
        && let Ok(k) = SigningKey::from_slice(&b)
    {
        return Ok(k);
    }
    let key = loop {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).expect("the system random number generator failed");
        if let Ok(k) = SigningKey::from_slice(&b) {
            break k;
        }
    };
    c.execute(
        "INSERT OR REPLACE INTO settings(key, value) VALUES('vapid', ?)",
        [key.to_bytes().to_vec()],
    )?;
    Ok(key)
}

/// The public half as browsers want it (`applicationServerKey`): an uncompressed point,
/// base64url without padding.
pub fn public_key(key: &SigningKey) -> String {
    B64URL.encode(key.verifying_key().to_sec1_point(false).as_bytes())
}

/// A VAPID `Authorization` header value for one endpoint.
pub fn authorization(key: &SigningKey, endpoint: &url::Url, subject: &str, now_ms: i64) -> String {
    let aud = endpoint.origin().ascii_serialization();
    let header = B64URL.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
    let claims = B64URL.encode(
        serde_json::json!({ "aud": aud, "exp": now_ms / 1000 + 12 * 3600, "sub": subject })
            .to_string(),
    );
    let input = format!("{header}.{claims}");
    let sig: Signature = key.sign(input.as_bytes());
    format!(
        "vapid t={input}.{}, k={}",
        B64URL.encode(sig.to_bytes()),
        public_key(key)
    )
}

/// Checks a subscription endpoint against the allowed push services.
pub fn check_endpoint(
    endpoint: &str,
    extra_hosts: &[String],
    allow_http: bool,
) -> ApiResult<url::Url> {
    let bad = || {
        ApiError::bad(
            "PUSH_ENDPOINT",
            "That isn't a push service this server sends to.",
        )
    };
    if endpoint.len() > MAX_ENDPOINT {
        return Err(bad());
    }
    let url = url::Url::parse(endpoint).map_err(|_| bad())?;
    if !(url.scheme() == "https" || (allow_http && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(bad());
    }
    let host = url.host_str().ok_or_else(bad)?.to_ascii_lowercase();
    let allowed = DEFAULT_HOSTS
        .iter()
        .copied()
        .chain(extra_hosts.iter().map(String::as_str))
        .any(|h| match h.strip_prefix('.') {
            Some(suffix) => host.ends_with(&format!(".{suffix}")),
            None => host == h,
        });
    if allowed { Ok(url) } else { Err(bad()) }
}

/// Body of `PUT /v1/push`.
#[derive(Deserialize)]
pub struct Subscription {
    endpoint: String,
}

/// `PUT /v1/push`: wake this device when something arrives for it.
pub async fn subscribe(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Json(sub): Json<Subscription>,
) -> ApiResult<StatusCode> {
    if !s.cfg.push {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "PUSH_OFF",
            "Push is turned off on this server.",
        ));
    }
    let url = check_endpoint(&sub.endpoint, &s.cfg.push_hosts, s.cfg.push_allow_http)?;
    s.with_db(move |c| {
        c.execute(
            "INSERT INTO push_subscriptions(device, endpoint, created) VALUES(?, ?, ?)
             ON CONFLICT(device) DO UPDATE SET endpoint = excluded.endpoint, created = excluded.created",
            params![me.id, url.as_str(), now()],
        )?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// `DELETE /v1/push`: stop waking this device.
pub async fn unsubscribe(State(s): State<Arc<AppState>>, me: AuthDevice) -> ApiResult<StatusCode> {
    s.with_db(move |c| {
        c.execute("DELETE FROM push_subscriptions WHERE device = ?", [me.id])?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// Picks the endpoints to wake (skipping devices woken in the last minute) and marks them.
fn due(c: &Connection, devices: &[String]) -> Result<Vec<(String, String)>, rusqlite::Error> {
    let t = now();
    let mut out = vec![];
    for d in devices {
        let row: Option<(String, i64)> = c
            .query_row(
                "SELECT p.endpoint, p.last_push FROM push_subscriptions p JOIN devices d ON d.id = p.device
                 WHERE p.device = ? AND d.revoked = 0",
                [d],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((endpoint, last)) = row
            && t - last >= MIN_INTERVAL_MS
        {
            c.execute(
                "UPDATE push_subscriptions SET last_push = ? WHERE device = ?",
                params![t, d],
            )?;
            out.push((d.clone(), endpoint));
        }
    }
    Ok(out)
}

/// Wakes these devices in the background. Never fails the request that caused it.
pub fn wake(s: &Arc<AppState>, devices: Vec<String>) {
    if !s.cfg.push || devices.is_empty() {
        return;
    }
    let s = s.clone();
    tokio::spawn(async move {
        let picked = s
            .with_db(move |c| Ok((vapid_key(c)?, due(c, &devices)?)))
            .await;
        let Ok((key, targets)) = picked else { return };
        for (device, endpoint) in targets {
            let Ok(url) = url::Url::parse(&endpoint) else {
                continue;
            };
            let auth = authorization(&key, &url, &s.cfg.push_subject(), now());
            let res = s
                .http
                .post(url)
                .header("authorization", auth)
                .header("ttl", "86400")
                .header("urgency", "normal")
                .header("content-length", "0")
                .send()
                .await;
            match res {
                Ok(r) if r.status().is_success() => {
                    s.metrics
                        .pushes
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                // The subscription is gone (the person turned notifications off).
                Ok(r) if matches!(r.status().as_u16(), 404 | 410) => {
                    let _ = s
                        .with_db(move |c| {
                            c.execute("DELETE FROM push_subscriptions WHERE device = ?", [device])?;
                            Ok(())
                        })
                        .await;
                }
                Ok(r) => tracing::debug!(status = %r.status(), "push service refused a wake-up"),
                Err(e) => tracing::debug!(error = %e, "push service unreachable"),
            }
        }
    });
}

/// The closet's other devices (for a new sync message).
pub fn others(
    c: &Connection,
    collection: &str,
    sender: &str,
) -> Result<Vec<String>, rusqlite::Error> {
    let mut st =
        c.prepare("SELECT id FROM devices WHERE collection = ? AND id != ? AND revoked = 0")?;
    st.query_map([collection, sender], |r| r.get(0))?.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{VerifyingKey, signature::Verifier};

    #[test]
    fn vapid_tokens_verify_with_the_public_key() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE settings(key TEXT PRIMARY KEY, value BLOB NOT NULL)")
            .unwrap();
        let key = vapid_key(&c).unwrap();
        assert_eq!(
            public_key(&vapid_key(&c).unwrap()),
            public_key(&key),
            "kept, not remade"
        );
        let url = url::Url::parse("https://fcm.googleapis.com/fcm/send/abc").unwrap();
        let h = authorization(&key, &url, "https://closet.example", 1_700_000_000_000);
        let (t, k) = h
            .strip_prefix("vapid t=")
            .unwrap()
            .split_once(", k=")
            .unwrap();
        assert_eq!(k, public_key(&key));
        let (input, sig) = t.rsplit_once('.').unwrap();
        let claims: serde_json::Value =
            serde_json::from_slice(&B64URL.decode(input.split('.').nth(1).unwrap()).unwrap())
                .unwrap();
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        assert_eq!(claims["sub"], "https://closet.example");
        assert_eq!(claims["exp"], 1_700_000_000 + 12 * 3600);
        let vk = VerifyingKey::from_sec1_bytes(&B64URL.decode(k).unwrap()).unwrap();
        let sig = Signature::from_slice(&B64URL.decode(sig).unwrap()).unwrap();
        vk.verify(input.as_bytes(), &sig).unwrap();
    }

    #[test]
    fn only_known_push_services_over_https() {
        let ok = |e: &str| check_endpoint(e, &["ntfy.example.org".into()], false).is_ok();
        assert!(ok("https://fcm.googleapis.com/fcm/send/x"));
        assert!(ok("https://wns2-par02p.notify.windows.com/w/?token=x"));
        assert!(ok("https://web.push.apple.com/abc"));
        assert!(ok("https://ntfy.example.org/up123"));
        assert!(!ok("http://fcm.googleapis.com/fcm/send/x"), "plain HTTP");
        assert!(
            !ok("https://notify.windows.com.evil.example/x"),
            "suffix tricks"
        );
        assert!(!ok("https://evilnotify.windows.com/x"), "not a subdomain");
        assert!(!ok("https://127.0.0.1/x"), "not a push service");
        assert!(!ok("https://user:pw@fcm.googleapis.com/x"));
        assert!(!ok(&format!(
            "https://fcm.googleapis.com/{}",
            "x".repeat(MAX_ENDPOINT)
        )));
    }
}
