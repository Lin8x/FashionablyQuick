//! The sync API: opaque messages per closet, encrypted photo blobs, friend-share packages and
//! device mailboxes. Everything stored here was encrypted on a device; the server sees sizes,
//! times and which device sent what.

use crate::AppState;
use crate::auth::AuthDevice;
use crate::db::now;
use crate::error::{ApiError, ApiResult};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use std::sync::Arc;

/// Message kinds a closet's devices exchange.
pub const MESSAGE_KINDS: &[&str] = &["batch", "keys"];
/// Kinds a device may drop in another device's mailbox.
pub const MAILBOX_KINDS: &[&str] = &["device-invite", "share-key", "share-revoke"];
/// Largest mailbox message.
pub const MAX_MAILBOX_BYTES: usize = 64 * 1024;
/// Most waiting mailbox messages per device.
pub const MAX_MAILBOX: i64 = 1000;

fn kind_header(h: &HeaderMap, allowed: &[&str]) -> ApiResult<String> {
    let k = h
        .get("x-fq-kind")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if allowed.contains(&k) {
        Ok(k.to_owned())
    } else {
        Err(ApiError::bad(
            "INVALID_KIND",
            format!("X-FQ-Kind must be one of: {}", allowed.join(", ")),
        ))
    }
}

fn charge(c: &Connection, collection: &str, add: i64) -> ApiResult<()> {
    let (used, quota): (i64, i64) = c.query_row(
        "SELECT used, quota FROM collections WHERE id = ?",
        [collection],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if add > 0 && used + add > quota {
        return Err(ApiError::new(
            StatusCode::INSUFFICIENT_STORAGE,
            "QUOTA",
            "This closet has used its storage on the server. Ask the server operator for more.",
        ));
    }
    c.execute(
        "UPDATE collections SET used = MAX(0, used + ?) WHERE id = ?",
        params![add, collection],
    )?;
    Ok(())
}

fn uuid(id: &str) -> ApiResult<()> {
    uuid::Uuid::parse_str(id)
        .map(|_| ())
        .map_err(|_| ApiError::bad("INVALID_ID", "IDs are UUIDs."))
}

/// `POST /v1/messages`: stores a batch or key update for the closet's other devices.
pub async fn post_message(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<serde_json::Value>> {
    let kind = kind_header(&headers, MESSAGE_KINDS)?;
    if body.is_empty() {
        return Err(ApiError::bad("EMPTY", "Nothing to store."));
    }
    let (seq, others) = s
        .with_db(move |c| {
            let tx = c.unchecked_transaction()?;
            charge(&tx, &me.collection, body.len() as i64)?;
            tx.execute(
                "INSERT INTO messages(collection, sender, kind, body, created) VALUES(?, ?, ?, ?, ?)",
                params![me.collection, me.id, kind, body.to_vec(), now()],
            )?;
            let seq = tx.last_insert_rowid();
            let others = crate::push::others(&tx, &me.collection, &me.id)?;
            tx.commit()?;
            Ok((seq, others))
        })
        .await?;
    crate::push::wake(&s, others);
    s.metrics
        .messages
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(Json(serde_json::json!({ "seq": seq })))
}

/// Paging for message lists.
#[derive(Deserialize)]
pub struct Page {
    #[serde(default)]
    after: i64,
    #[serde(default)]
    limit: Option<i64>,
}

/// `GET /v1/messages?after=N&limit=M`: messages after a sequence number, oldest first.
pub async fn get_messages(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Query(p): Query<Page>,
) -> ApiResult<Json<serde_json::Value>> {
    let limit = p.limit.unwrap_or(100).clamp(1, 500);
    s.with_db(move |c| {
        let mut stmt = c.prepare("SELECT seq, sender, kind, body, created FROM messages WHERE collection = ? AND seq > ? ORDER BY seq LIMIT ?")?;
        let rows: Vec<serde_json::Value> = stmt
            .query_map(params![me.collection, p.after, limit + 1], |r| {
                Ok(serde_json::json!({
                    "seq": r.get::<_, i64>(0)?,
                    "sender": r.get::<_, String>(1)?,
                    "kind": r.get::<_, String>(2)?,
                    "body": B64.encode(r.get::<_, Vec<u8>>(3)?),
                    "created": r.get::<_, i64>(4)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        let more = rows.len() as i64 > limit;
        let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
        Ok(Json(serde_json::json!({ "messages": rows, "more": more })))
    })
    .await
}

/// `PUT /v1/blobs/{id}`: stores an encrypted photo.
pub async fn put_blob(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult<StatusCode> {
    uuid(&id)?;
    let dir = s.cfg.data_dir.join("blobs").join(&me.collection);
    let path = dir.join(&id);
    let len = body.len() as i64;
    let (col, bid) = (me.collection.clone(), id.clone());
    s.with_db(move |c| {
        let old: i64 = c.query_row("SELECT size FROM blobs WHERE collection = ? AND id = ?", params![col, bid], |r| r.get(0)).optional()?.unwrap_or(0);
        let tx = c.unchecked_transaction()?;
        charge(&tx, &col, len - old)?;
        tx.execute(
            "INSERT INTO blobs(collection, id, size, created) VALUES(?, ?, ?, ?) ON CONFLICT(collection, id) DO UPDATE SET size = excluded.size",
            params![col, bid, len, now()],
        )?;
        std::fs::create_dir_all(&dir).map_err(ApiError::internal)?;
        let tmp = dir.join(format!(".{bid}.tmp"));
        std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, &path)).map_err(ApiError::internal)?;
        tx.commit()?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// `GET /v1/blobs/{id}`
pub async fn get_blob(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    uuid(&id)?;
    let path = s.cfg.data_dir.join("blobs").join(&me.collection).join(&id);
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| ApiError::not_found())?;
    Ok(([("content-type", "application/octet-stream")], bytes).into_response())
}

/// `DELETE /v1/blobs/{id}`
pub async fn delete_blob(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    uuid(&id)?;
    let path = s.cfg.data_dir.join("blobs").join(&me.collection).join(&id);
    s.with_db(move |c| {
        let size: i64 = c
            .query_row(
                "SELECT size FROM blobs WHERE collection = ? AND id = ?",
                params![me.collection, id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(ApiError::not_found)?;
        c.execute(
            "DELETE FROM blobs WHERE collection = ? AND id = ?",
            params![me.collection, id],
        )?;
        charge(c, &me.collection, -size)?;
        let _ = std::fs::remove_file(path);
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// `POST /v1/mailbox/{device}`: drops a share invitation or revocation for another device.
pub async fn post_mailbox(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(recipient): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let kind = kind_header(&headers, MAILBOX_KINDS)?;
    if body.len() > MAX_MAILBOX_BYTES || body.is_empty() {
        return Err(ApiError::bad(
            "SIZE",
            "Mailbox messages are 1 byte to 64 KiB.",
        ));
    }
    s.with_db(move |c| {
        let known: i64 = c.query_row(
            "SELECT COUNT(*) FROM devices WHERE id = ? AND revoked = 0",
            [&recipient],
            |r| r.get(0),
        )?;
        if known == 0 {
            return Err(ApiError::not_found());
        }
        let waiting: i64 = c.query_row(
            "SELECT COUNT(*) FROM mailbox WHERE recipient = ?",
            [&recipient],
            |r| r.get(0),
        )?;
        if waiting >= MAX_MAILBOX {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "MAILBOX_FULL",
                "That device has too many waiting messages.",
            ));
        }
        c.execute(
            "INSERT INTO mailbox(recipient, sender, kind, body, created) VALUES(?, ?, ?, ?, ?)",
            params![recipient, me.id, kind, body.to_vec(), now()],
        )?;
        Ok(recipient)
    })
    .await
    .map(|recipient| {
        crate::push::wake(&s, vec![recipient]);
        StatusCode::NO_CONTENT
    })
}

/// `GET /v1/mailbox`
pub async fn get_mailbox(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
) -> ApiResult<Json<serde_json::Value>> {
    s.with_db(move |c| {
        let mut stmt = c.prepare("SELECT id, sender, kind, body, created FROM mailbox WHERE recipient = ? ORDER BY id LIMIT 200")?;
        let rows: Vec<serde_json::Value> = stmt
            .query_map([&me.id], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "sender": r.get::<_, String>(1)?,
                    "kind": r.get::<_, String>(2)?,
                    "body": B64.encode(r.get::<_, Vec<u8>>(3)?),
                    "created": r.get::<_, i64>(4)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Json(serde_json::json!({ "messages": rows })))
    })
    .await
}

/// `DELETE /v1/mailbox/{id}`
pub async fn delete_mailbox(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    s.with_db(move |c| {
        c.execute(
            "DELETE FROM mailbox WHERE id = ? AND recipient = ?",
            params![id, me.id],
        )?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

fn readers(h: &HeaderMap) -> ApiResult<Vec<String>> {
    let v = h
        .get("x-fq-readers")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let list: Vec<String> = v
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    if list.is_empty()
        || list.len() > 64
        || list
            .iter()
            .any(|d| d.len() != 16 || !d.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(ApiError::bad(
            "INVALID_READERS",
            "X-FQ-Readers lists 1 to 64 device IDs.",
        ));
    }
    Ok(list)
}

/// `PUT /v1/shares/{id}`: publishes the latest package of a share.
pub async fn put_share(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    uuid(&id)?;
    let readers = serde_json::to_string(&readers(&headers)?).map_err(ApiError::internal)?;
    s.with_db(move |c| {
        let existing: Option<(String, i64)> = c
            .query_row("SELECT collection, length(package) FROM shares WHERE id = ?", [&id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        if let Some((col, _)) = &existing
            && *col != me.collection
        {
            return Err(ApiError::forbidden("That share belongs to another closet."));
        }
        let tx = c.unchecked_transaction()?;
        charge(&tx, &me.collection, body.len() as i64 - existing.map_or(0, |e| e.1))?;
        tx.execute(
            "INSERT INTO shares(id, collection, readers, package, updated) VALUES(?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET readers = excluded.readers, package = excluded.package, updated = excluded.updated",
            params![id, me.collection, readers, body.to_vec(), now()],
        )?;
        tx.commit()?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// `GET /v1/shares/{id}`: the latest package, for a listed reader device or the owner's devices.
pub async fn get_share(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    uuid(&id)?;
    s.with_db(move |c| {
        let row: Option<(String, String, Vec<u8>)> = c
            .query_row(
                "SELECT collection, readers, package FROM shares WHERE id = ?",
                [&id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (col, readers, package) = row.ok_or_else(ApiError::not_found)?;
        let readers: Vec<String> = serde_json::from_str(&readers).unwrap_or_default();
        if col != me.collection && !readers.contains(&me.id) {
            return Err(ApiError::not_found());
        }
        Ok(([("content-type", "application/octet-stream")], package).into_response())
    })
    .await
}

/// `DELETE /v1/shares/{id}`: removes a revoked share's package.
pub async fn delete_share(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    uuid(&id)?;
    s.with_db(move |c| {
        let size: i64 = c
            .query_row(
                "SELECT length(package) FROM shares WHERE id = ? AND collection = ?",
                params![id, me.collection],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(ApiError::not_found)?;
        c.execute("DELETE FROM shares WHERE id = ?", [&id])?;
        charge(c, &me.collection, -size)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

/// `GET /v1/usage`: the closet's storage on this server.
pub async fn usage(
    State(s): State<Arc<AppState>>,
    me: AuthDevice,
) -> ApiResult<Json<serde_json::Value>> {
    s.with_db(move |c| {
        let (used, quota): (i64, i64) = c.query_row(
            "SELECT used, quota FROM collections WHERE id = ?",
            [&me.collection],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(Json(serde_json::json!({ "used": used, "quota": quota })))
    })
    .await
}

/// `GET /v1/info`: public facts about this server.
pub async fn info(State(s): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let push_key = if s.cfg.push {
        s.with_db(|c| Ok(crate::push::public_key(&crate::push::vapid_key(c)?)))
            .await
            .ok()
    } else {
        None
    };
    Json(serde_json::json!({
        "name": "FashionablyQuick",
        "version": fq_core::VERSION,
        "registration": "invite",
        "maxUpload": s.cfg.max_upload,
        "pushKey": push_key,
        "legacyImport": s.legacy_available(),
    }))
}

/// `GET /healthz`: the process is running.
pub async fn healthz() -> &'static str {
    "ok"
}

/// `GET /readyz`: the database answers.
pub async fn readyz(State(s): State<Arc<AppState>>) -> ApiResult<&'static str> {
    s.with_db(|c| {
        c.query_row("SELECT 1", [], |_| Ok(()))?;
        Ok("ready")
    })
    .await
}

/// `GET /metrics` (when `METRICS=on`): Prometheus text format. Counts only; nothing about
/// closet contents.
pub async fn metrics(State(s): State<Arc<AppState>>) -> ApiResult<Response> {
    if !s.cfg.metrics {
        return Err(ApiError::not_found());
    }
    let requests = s
        .metrics
        .requests
        .load(std::sync::atomic::Ordering::Relaxed);
    let messages = s
        .metrics
        .messages
        .load(std::sync::atomic::Ordering::Relaxed);
    let pushes = s.metrics.pushes.load(std::sync::atomic::Ordering::Relaxed);
    let (collections, devices, bytes): (i64, i64, i64) = s
        .with_db(|c| {
            Ok(c.query_row(
                "SELECT (SELECT COUNT(*) FROM collections), (SELECT COUNT(*) FROM devices WHERE revoked = 0), (SELECT COALESCE(SUM(used), 0) FROM collections)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .await?;
    let body = format!(
        "# HELP fashionablyquick_requests_total HTTP requests served.\n# TYPE fashionablyquick_requests_total counter\nfashionablyquick_requests_total {requests}\n\
         # HELP fashionablyquick_messages_total Sync messages stored since start.\n# TYPE fashionablyquick_messages_total counter\nfashionablyquick_messages_total {messages}\n\
         # HELP fashionablyquick_pushes_total Empty Web Push wake-ups accepted by push services since start.\n# TYPE fashionablyquick_pushes_total counter\nfashionablyquick_pushes_total {pushes}\n\
         # HELP fashionablyquick_collections Closets on this server.\n# TYPE fashionablyquick_collections gauge\nfashionablyquick_collections {collections}\n\
         # HELP fashionablyquick_devices Active devices.\n# TYPE fashionablyquick_devices gauge\nfashionablyquick_devices {devices}\n\
         # HELP fashionablyquick_stored_bytes Encrypted bytes stored.\n# TYPE fashionablyquick_stored_bytes gauge\nfashionablyquick_stored_bytes {bytes}\n"
    );
    Ok(([("content-type", "text/plain; version=0.0.4")], body).into_response())
}
