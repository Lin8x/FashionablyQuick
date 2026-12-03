//! Device authentication.
//!
//! A device proves it holds its private key by signing a one-time server challenge with its
//! hybrid signature (context `relay-auth`, message `fashionablyquick relay auth v1|<nonce>`), and
//! gets a bearer token valid for 24 hours. Tokens and invite codes are stored only as SHA-256
//! hashes. A closet's first device registers with an operator invite code; later devices are
//! added by a device already in the closet.

use crate::AppState;
use crate::db::{self, hash, now, token};
use crate::error::{ApiError, ApiResult};
use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use fq_core::crypto::identity::{HybridSignature, PublicIdentity};
use fq_core::sync::batch::device_id;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How long a device token lasts.
pub const TOKEN_MS: i64 = 24 * 60 * 60 * 1000;
/// How long a challenge lasts.
pub const CHALLENGE_MS: i64 = 5 * 60 * 1000;

/// The authenticated device behind a request.
#[derive(Debug, Clone)]
pub struct AuthDevice {
    /// Device ID.
    pub id: String,
    /// Its closet's collection ID.
    pub collection: String,
}

impl FromRequestParts<Arc<AppState>> for AuthDevice {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let t = header
            .strip_prefix("Bearer ")
            .ok_or_else(ApiError::unauthorized)?
            .trim()
            .to_owned();
        let h = hash(&t);
        state
            .with_db(move |c| {
                let row: Option<(String, String)> = c
                    .query_row(
                        "SELECT d.id, d.collection FROM tokens t JOIN devices d ON d.id = t.device
                         WHERE t.hash = ? AND t.expires > ? AND d.revoked = 0",
                        params![h, now()],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (id, collection) = row.ok_or_else(ApiError::unauthorized)?;
                c.execute(
                    "UPDATE devices SET last_seen = ? WHERE id = ?",
                    params![now(), id],
                )?;
                Ok(AuthDevice { id, collection })
            })
            .await
    }
}

/// A fresh challenge.
#[derive(Serialize)]
pub struct Challenge {
    nonce: String,
    expires: i64,
}

/// `POST /v1/auth/challenge`
pub async fn challenge(State(s): State<Arc<AppState>>) -> ApiResult<Json<Challenge>> {
    let nonce = token();
    let expires = now() + CHALLENGE_MS;
    let n = nonce.clone();
    s.with_db(move |c| {
        db::sweep(c)?;
        c.execute(
            "INSERT INTO challenges(nonce, expires) VALUES(?, ?)",
            params![n, expires],
        )?;
        Ok(())
    })
    .await?;
    Ok(Json(Challenge { nonce, expires }))
}

fn consume_challenge(c: &rusqlite::Connection, nonce: &str) -> ApiResult<()> {
    let n = c.execute(
        "DELETE FROM challenges WHERE nonce = ? AND expires > ?",
        params![nonce, now()],
    )?;
    if n == 0 {
        return Err(ApiError::bad(
            "CHALLENGE_EXPIRED",
            "Request a new challenge and try again.",
        ));
    }
    Ok(())
}

pub use fq_core::sync::relay::auth_message;

fn check_proof(public: &PublicIdentity, nonce: &str, signature: &str) -> ApiResult<()> {
    let sig = B64
        .decode(signature)
        .ok()
        .and_then(|b| HybridSignature::from_bytes(&b).ok())
        .ok_or_else(ApiError::unauthorized)?;
    public
        .verify(
            fq_core::sync::relay::AUTH_CONTEXT,
            &auth_message(nonce),
            &sig,
        )
        .map_err(|_| ApiError::unauthorized())
}

fn parse_public(b64: &str) -> ApiResult<PublicIdentity> {
    B64.decode(b64)
        .ok()
        .and_then(|b| PublicIdentity::from_bytes(&b).ok())
        .ok_or_else(|| ApiError::bad("INVALID_KEY", "That isn't a FashionablyQuick device key."))
}

fn issue_token(c: &rusqlite::Connection, device: &str) -> ApiResult<(String, i64)> {
    let t = token();
    let expires = now() + TOKEN_MS;
    c.execute(
        "INSERT INTO tokens(hash, device, expires) VALUES(?, ?, ?)",
        params![hash(&t), device, expires],
    )?;
    Ok((t, expires))
}

/// A device's credentials for the API.
#[derive(Serialize)]
pub struct TokenResponse {
    token: String,
    expires: i64,
    device: String,
    collection: String,
}

/// Registering a new closet.
#[derive(Deserialize)]
pub struct Register {
    invite: String,
    collection: String,
    public: String,
    nonce: String,
    signature: String,
}

/// `POST /v1/register`
pub async fn register(
    State(s): State<Arc<AppState>>,
    Json(r): Json<Register>,
) -> ApiResult<Json<TokenResponse>> {
    let public = parse_public(&r.public)?;
    if uuid::Uuid::parse_str(&r.collection).is_err() {
        return Err(ApiError::bad(
            "INVALID_COLLECTION",
            "The closet ID must be a UUID.",
        ));
    }
    check_proof(&public, &r.nonce, &r.signature)?;
    let device = device_id(&public);
    s.with_db(move |c| {
        consume_challenge(c, &r.nonce)?;
        let tx = c.unchecked_transaction()?;
        let invite: Option<i64> = tx
            .query_row(
                "SELECT quota FROM invites WHERE code_hash = ? AND used_by IS NULL AND revoked = 0 AND expires > ?",
                params![hash(r.invite.trim()), now()],
                |row| row.get(0),
            )
            .optional()?;
        let quota = invite.ok_or_else(|| ApiError::forbidden("That invite code isn't valid. Ask the server operator for a new one."))?;
        let exists: bool = tx.query_row("SELECT COUNT(*) FROM collections WHERE id = ?", [&r.collection], |row| row.get::<_, i64>(0))? > 0;
        if exists {
            return Err(ApiError::new(axum::http::StatusCode::CONFLICT, "EXISTS", "That closet is already on this server."));
        }
        tx.execute("INSERT INTO collections(id, quota, created) VALUES(?, ?, ?)", params![r.collection, quota, now()])?;
        tx.execute(
            "INSERT INTO devices(id, collection, public, created, last_seen) VALUES(?, ?, ?, ?, ?)",
            params![device, r.collection, public.to_bytes(), now(), now()],
        )?;
        tx.execute("UPDATE invites SET used_by = ? WHERE code_hash = ?", params![r.collection, hash(r.invite.trim())])?;
        let (token, expires) = issue_token(&tx, &device)?;
        tx.commit()?;
        Ok(Json(TokenResponse { token, expires, device, collection: r.collection }))
    })
    .await
}

/// Signing in an existing device.
#[derive(Deserialize)]
pub struct SignIn {
    device: String,
    nonce: String,
    signature: String,
}

/// `POST /v1/auth/token`
pub async fn sign_in(
    State(s): State<Arc<AppState>>,
    Json(r): Json<SignIn>,
) -> ApiResult<Json<TokenResponse>> {
    s.with_db(move |c| {
        let row: Option<(Vec<u8>, String)> = c
            .query_row(
                "SELECT public, collection FROM devices WHERE id = ? AND revoked = 0",
                [&r.device],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (public, collection) = row.ok_or_else(ApiError::unauthorized)?;
        let public = PublicIdentity::from_bytes(&public).map_err(ApiError::internal)?;
        check_proof(&public, &r.nonce, &r.signature)?;
        consume_challenge(c, &r.nonce)?;
        let (token, expires) = issue_token(c, &r.device)?;
        Ok(Json(TokenResponse {
            token,
            expires,
            device: r.device,
            collection,
        }))
    })
    .await
}

/// Adding a device to the caller's closet.
#[derive(Deserialize)]
pub struct AddDevice {
    public: String,
}

/// Most devices per closet.
pub const MAX_DEVICES: i64 = 32;

/// `POST /v1/devices`
pub async fn add_device(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Json(r): Json<AddDevice>,
) -> ApiResult<Json<serde_json::Value>> {
    let public = parse_public(&r.public)?;
    let id = device_id(&public);
    s.with_db(move |c| {
        let count: i64 = c.query_row("SELECT COUNT(*) FROM devices WHERE collection = ? AND revoked = 0", [&me.collection], |row| row.get(0))?;
        if count >= MAX_DEVICES {
            return Err(ApiError::forbidden("This closet has the most devices a server allows."));
        }
        let other: Option<String> = c.query_row("SELECT collection FROM devices WHERE id = ?", [&id], |row| row.get(0)).optional()?;
        match other {
            Some(col) if col != me.collection => return Err(ApiError::forbidden("That device belongs to another closet.")),
            Some(_) => {}
            None => {
                c.execute(
                    "INSERT INTO devices(id, collection, public, created, last_seen) VALUES(?, ?, ?, ?, ?)",
                    params![id, me.collection, public.to_bytes(), now(), 0],
                )?;
            }
        }
        Ok(Json(serde_json::json!({ "device": id })))
    })
    .await
}

/// `GET /v1/devices`
pub async fn list_devices(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
) -> ApiResult<Json<serde_json::Value>> {
    s.with_db(move |c| {
        let mut stmt = c.prepare("SELECT id, public, created, last_seen, revoked FROM devices WHERE collection = ? ORDER BY created")?;
        let rows = stmt
            .query_map([&me.collection], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, String>(0)?,
                    "public": B64.encode(r.get::<_, Vec<u8>>(1)?),
                    "created": r.get::<_, i64>(2)?,
                    "lastSeen": r.get::<_, i64>(3)?,
                    "revoked": r.get::<_, bool>(4)?,
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Json(serde_json::json!({ "devices": rows })))
    })
    .await
}

/// `DELETE /v1/devices/{id}`
pub async fn revoke_device(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<axum::http::StatusCode> {
    s.with_db(move |c| {
        let n = c.execute(
            "UPDATE devices SET revoked = 1 WHERE id = ? AND collection = ?",
            params![id, me.collection],
        )?;
        if n == 0 {
            return Err(ApiError::not_found());
        }
        c.execute("DELETE FROM tokens WHERE device = ?", [&id])?;
        Ok(axum::http::StatusCode::NO_CONTENT)
    })
    .await
}

/// `GET /v1/devices/{id}/public`: any registered device's public identity (public keys aren't
/// secret), so a friend can check who sent a share invitation.
pub async fn device_public(
    State(s): State<Arc<AppState>>,
    _me: AuthDevice,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    s.with_db(move |c| {
        let public: Vec<u8> = c
            .query_row(
                "SELECT public FROM devices WHERE id = ? AND revoked = 0",
                [&id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(ApiError::not_found)?;
        Ok(Json(
            serde_json::json!({ "device": id, "public": B64.encode(public) }),
        ))
    })
    .await
}
