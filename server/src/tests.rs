//! End-to-end tests of the relay with real fq-core replicas.

use super::*;
use axum::body::Body;
use axum::http::{Method, Request};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use fq_core::crypto::SecretKey;
use fq_core::domain::Item;
use fq_core::store::Replica;
use http_body_util::BodyExt;
use std::collections::HashMap;
use tower::ServiceExt;

struct Server {
    state: Arc<AppState>,
    dir: tempfile::TempDir,
}

fn config(dir: &std::path::Path, extra: &[(&str, &str)]) -> Config {
    let mut m: HashMap<String, String> = HashMap::new();
    m.insert("DATA_DIR".into(), dir.join("data").display().to_string());
    m.insert("WEB_DIR".into(), dir.join("web").display().to_string());
    m.insert("ADMIN_PASSWORD".into(), "operator password here".into());
    m.insert("METRICS".into(), "on".into());
    for (k, v) in extra {
        m.insert(k.to_string(), v.to_string());
    }
    Config::from_vars(|k| m.get(k).cloned()).unwrap()
}

impl Server {
    fn new() -> Server {
        Self::with(&[])
    }

    fn with(extra: &[(&str, &str)]) -> Server {
        Self::configured(extra, |_| {})
    }

    fn configured(extra: &[(&str, &str)], tweak: impl FnOnce(&mut Config)) -> Server {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("web")).unwrap();
        std::fs::write(
            dir.path().join("web/index.html"),
            "<!doctype html><title>FashionablyQuick</title>",
        )
        .unwrap();
        let mut cfg = config(dir.path(), extra);
        tweak(&mut cfg);
        let state = AppState::new(cfg).unwrap();
        Server { state, dir }
    }

    fn reopen(self) -> Server {
        let Server { state, dir } = self;
        let cfg = state.cfg.clone();
        drop(state);
        Server {
            state: AppState::new(cfg).unwrap(),
            dir,
        }
    }

    async fn call(&self, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let res = app(self.state.clone()).oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, headers, body)
    }

    async fn json(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(t) = token {
            b = b.header("authorization", format!("Bearer {t}"));
        }
        let (s, _, body) = self
            .call(b.body(Body::from(body.to_string())).unwrap())
            .await;
        (
            s,
            serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null),
        )
    }

    async fn raw(
        &self,
        method: Method,
        path: &str,
        token: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> (StatusCode, Vec<u8>) {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"));
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let (s, _, body) = self.call(b.body(Body::from(body)).unwrap()).await;
        (s, body)
    }

    fn invite(&self, quota: i64) -> String {
        let code = admin::invite_code();
        self.state
            .db
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO invites(code_hash, label, quota, created, expires) VALUES(?, 'test', ?, ?, ?)",
                rusqlite::params![db::hash(&code), quota, db::now(), db::now() + 86_400_000],
            )
            .unwrap();
        code
    }

    async fn nonce(&self) -> String {
        self.json(
            Method::POST,
            "/v1/auth/challenge",
            None,
            serde_json::json!({}),
        )
        .await
        .1["nonce"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn register(&self, r: &Replica, invite: &str) -> (StatusCode, serde_json::Value) {
        let nonce = self.nonce().await;
        self.json(
            Method::POST,
            "/v1/register",
            None,
            serde_json::json!({
                "invite": invite,
                "collection": r.collection(),
                "public": B64.encode(r.public_identity().to_bytes()),
                "nonce": nonce,
                "signature": B64.encode(r.sign_relay_auth(&nonce).unwrap()),
            }),
        )
        .await
    }

    async fn sign_in(&self, r: &Replica) -> (StatusCode, serde_json::Value) {
        let nonce = self.nonce().await;
        self.json(
            Method::POST,
            "/v1/auth/token",
            None,
            serde_json::json!({ "device": r.device_id(), "nonce": nonce, "signature": B64.encode(r.sign_relay_auth(&nonce).unwrap()) }),
        )
        .await
    }
}

fn closet() -> (Replica, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    (
        Replica::create(dir.path(), &SecretKey::generate().unwrap(), "laptop").unwrap(),
        dir,
    )
}

fn join(inviter: &mut Replica) -> (Replica, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let id = fq_core::crypto::identity::DeviceIdentity::generate().unwrap();
    let inv = inviter.invite(&id.public(), "phone").unwrap();
    (
        Replica::join(
            dir.path(),
            &SecretKey::generate().unwrap(),
            id,
            &inviter.public_identity(),
            &inv,
        )
        .unwrap(),
        dir,
    )
}

fn token(v: &serde_json::Value) -> String {
    v["token"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn health_info_and_security_headers() {
    let s = Server::new();
    let (st, h, body) = s
        .call(Request::get("/healthz").body(Body::empty()).unwrap())
        .await;
    assert_eq!((st, body.as_slice()), (StatusCode::OK, b"ok".as_slice()));
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert!(
        h["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'none'")
    );
    assert_eq!(
        s.call(Request::get("/readyz").body(Body::empty()).unwrap())
            .await
            .0,
        StatusCode::OK
    );
    let (st, info) = s
        .json(Method::GET, "/v1/info", None, serde_json::Value::Null)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(info["registration"], "invite");
    let (st, _, body) = s
        .call(Request::get("/metrics").body(Body::empty()).unwrap())
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        String::from_utf8(body)
            .unwrap()
            .contains("fashionablyquick_devices 0")
    );
}

#[tokio::test]
async fn the_web_app_is_served_with_a_fallback() {
    let s = Server::new();
    let (st, _, body) = s
        .call(
            Request::get("/closet/some/deep/link")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        String::from_utf8(body)
            .unwrap()
            .contains("FashionablyQuick")
    );
}

#[tokio::test]
async fn registration_needs_a_valid_invite_and_the_device_key() {
    let s = Server::new();
    let (r, _d) = closet();
    assert_eq!(s.register(&r, "WRONG-CODE").await.0, StatusCode::FORBIDDEN);
    let code = s.invite(10 << 20);
    // A signature from another key is refused.
    let (other, _d2) = closet();
    let nonce = s.nonce().await;
    let (st, _) = s
        .json(
            Method::POST,
            "/v1/register",
            None,
            serde_json::json!({
                "invite": code, "collection": r.collection(), "public": B64.encode(r.public_identity().to_bytes()),
                "nonce": nonce, "signature": B64.encode(other.sign_relay_auth(&nonce).unwrap()),
            }),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, v) = s.register(&r, &code).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["device"], r.device_id());
    // The same invite works once.
    let (r2, _d3) = closet();
    assert_eq!(s.register(&r2, &code).await.0, StatusCode::FORBIDDEN);
    // Signing in again works; a used challenge doesn't.
    assert_eq!(s.sign_in(&r).await.0, StatusCode::OK);
    let nonce = s.nonce().await;
    let body = serde_json::json!({ "device": r.device_id(), "nonce": nonce, "signature": B64.encode(r.sign_relay_auth(&nonce).unwrap()) });
    assert_eq!(
        s.json(Method::POST, "/v1/auth/token", None, body.clone())
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        s.json(Method::POST, "/v1/auth/token", None, body).await.0,
        StatusCode::BAD_REQUEST
    );
    // No token, no API.
    assert_eq!(
        s.json(Method::GET, "/v1/messages", None, serde_json::Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        s.json(
            Method::GET,
            "/v1/messages",
            Some("nonsense"),
            serde_json::Value::Null
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
}

/// Two devices sync a closet through the relay: the server only ever holds ciphertext.
#[tokio::test]
async fn two_devices_sync_through_the_relay() {
    let s = Server::new();
    let (mut a, _da) = closet();
    let (mut b, _db) = join(&mut a);
    let ta = token(&s.register(&a, &s.invite(50 << 20)).await.1);
    let (st, _) = s
        .json(
            Method::POST,
            "/v1/devices",
            Some(&ta),
            serde_json::json!({ "public": B64.encode(b.public_identity().to_bytes()) }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let tb = token(&s.sign_in(&b).await.1);

    let mut item = Item::new("Linen shirt");
    a.put_item(&mut item).unwrap();
    let batch = a.seal_batch(&a.local_ops().unwrap()).unwrap();
    let (st, _) = s
        .raw(
            Method::POST,
            "/v1/messages",
            &ta,
            &[("x-fq-kind", "batch")],
            batch.clone(),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    // The server stored no plaintext.
    let stored: Vec<u8> = s
        .state
        .db
        .lock()
        .unwrap()
        .query_row("SELECT body FROM messages", [], |r| r.get(0))
        .unwrap();
    assert!(!stored.windows(11).any(|w| w == b"Linen shirt"));

    let (st, page) = s
        .json(
            Method::GET,
            "/v1/messages?after=0",
            Some(&tb),
            serde_json::Value::Null,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    for m in page["messages"].as_array().unwrap() {
        let body = B64.decode(m["body"].as_str().unwrap()).unwrap();
        b.receive_batch(m["sender"].as_str().unwrap(), &body)
            .unwrap();
    }
    assert_eq!(b.items().unwrap(), vec![item]);
    // Paging.
    let last = page["messages"].as_array().unwrap().last().unwrap()["seq"]
        .as_i64()
        .unwrap();
    let (_, empty) = s
        .json(
            Method::GET,
            &format!("/v1/messages?after={last}"),
            Some(&tb),
            serde_json::Value::Null,
        )
        .await;
    assert!(empty["messages"].as_array().unwrap().is_empty());
    assert_eq!(
        s.raw(
            Method::POST,
            "/v1/messages",
            &ta,
            &[("x-fq-kind", "bogus")],
            vec![1]
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

/// A stand-in push service that records what it receives.
async fn fake_push_service() -> (
    String,
    tokio::sync::mpsc::UnboundedReceiver<(String, String, usize)>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let app = axum::Router::new().route(
        "/push/{id}",
        axum::routing::post(
            move |axum::extract::Path(id): axum::extract::Path<String>,
                  h: axum::http::HeaderMap,
                  body: axum::body::Bytes| {
                let tx = tx.clone();
                async move {
                    let auth = h
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_owned();
                    tx.send((id.clone(), auth, body.len())).unwrap();
                    if id == "gone" {
                        StatusCode::GONE
                    } else {
                        StatusCode::CREATED
                    }
                }
            },
        ),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://127.0.0.1:{}", addr.port()), rx)
}

#[tokio::test(flavor = "multi_thread")]
async fn devices_are_woken_by_empty_pushes() {
    let (service, mut rx) = fake_push_service().await;
    let s = Server::configured(&[("PUSH_HOSTS", "127.0.0.1")], |c| c.push_allow_http = true);
    let (_, info) = s
        .json(Method::GET, "/v1/info", None, serde_json::Value::Null)
        .await;
    let key = info["pushKey"].as_str().unwrap().to_owned();
    let (mut a, _da) = closet();
    let (b, _db) = join(&mut a);
    let ta = token(&s.register(&a, &s.invite(50 << 20)).await.1);
    s.json(
        Method::POST,
        "/v1/devices",
        Some(&ta),
        serde_json::json!({ "public": B64.encode(b.public_identity().to_bytes()) }),
    )
    .await;
    let tb = token(&s.sign_in(&b).await.1);

    // Only known push services.
    let (st, _) = s
        .json(
            Method::PUT,
            "/v1/push",
            Some(&tb),
            serde_json::json!({ "endpoint": "https://attacker.example/x" }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = s
        .json(
            Method::PUT,
            "/v1/push",
            Some(&tb),
            serde_json::json!({ "endpoint": format!("{service}/push/b") }),
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    // A's batch wakes B (not A), with an empty body and a VAPID token for the relay's key.
    let send = |n: u8| {
        s.raw(
            Method::POST,
            "/v1/messages",
            &ta,
            &[("x-fq-kind", "batch")],
            vec![n; 10],
        )
    };
    assert_eq!(send(1).await.0, StatusCode::OK);
    let (id, auth, len) = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!((id.as_str(), len), ("b", 0));
    assert!(
        auth.starts_with("vapid t=") && auth.ends_with(&format!(", k={key}")),
        "{auth}"
    );
    // At most one wake-up a minute.
    assert_eq!(send(2).await.0, StatusCode::OK);
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv())
            .await
            .is_err()
    );

    // A mailbox message wakes its recipient; a gone subscription is forgotten.
    let ma = token(&s.sign_in(&a).await.1);
    s.json(
        Method::PUT,
        "/v1/push",
        Some(&ma),
        serde_json::json!({ "endpoint": format!("{service}/push/gone") }),
    )
    .await;
    let (st, _) = s
        .raw(
            Method::POST,
            &format!("/v1/mailbox/{}", a.device_id()),
            &tb,
            &[("x-fq-kind", "share-key")],
            vec![7],
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (id, _, _) = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(id, "gone");
    for _ in 0..50 {
        let n: i64 = s
            .state
            .db
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM push_subscriptions", [], |r| r.get(0))
            .unwrap();
        if n == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let n: i64 = s
        .state
        .db
        .lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM push_subscriptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    // Unsubscribing.
    assert_eq!(
        s.raw(Method::DELETE, "/v1/push", &tb, &[], vec![]).await.0,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn push_can_be_turned_off() {
    let s = Server::with(&[("PUSH", "off")]);
    let (_, info) = s
        .json(Method::GET, "/v1/info", None, serde_json::Value::Null)
        .await;
    assert!(info["pushKey"].is_null());
}

#[tokio::test]
async fn removing_a_device_cuts_it_off_and_key_updates_travel() {
    let s = Server::new();
    let (mut a, _da) = closet();
    let (b, _db) = join(&mut a);
    let ta = token(&s.register(&a, &s.invite(50 << 20)).await.1);
    s.json(
        Method::POST,
        "/v1/devices",
        Some(&ta),
        serde_json::json!({ "public": B64.encode(b.public_identity().to_bytes()) }),
    )
    .await;
    let tb = token(&s.sign_in(&b).await.1);
    let (st, list) = s
        .json(
            Method::GET,
            "/v1/devices",
            Some(&ta),
            serde_json::Value::Null,
        )
        .await;
    assert_eq!(
        (st, list["devices"].as_array().unwrap().len()),
        (StatusCode::OK, 2)
    );
    a.revoke_device(b.device_id()).unwrap();
    for m in a.outgoing().unwrap() {
        assert_eq!(
            s.raw(
                Method::POST,
                "/v1/messages",
                &ta,
                &[("x-fq-kind", &m.kind)],
                m.body
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    let path = format!("/v1/devices/{}", b.device_id());
    assert_eq!(
        s.raw(Method::DELETE, &path, &ta, &[], vec![]).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        s.json(
            Method::GET,
            "/v1/messages",
            Some(&tb),
            serde_json::Value::Null
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(s.sign_in(&b).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn quotas_are_enforced() {
    let s = Server::new();
    let (a, _d) = closet();
    let t = token(&s.register(&a, &s.invite(1000)).await.1);
    assert_eq!(
        s.raw(
            Method::POST,
            "/v1/messages",
            &t,
            &[("x-fq-kind", "batch")],
            vec![0; 900]
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        s.raw(
            Method::POST,
            "/v1/messages",
            &t,
            &[("x-fq-kind", "batch")],
            vec![0; 200]
        )
        .await
        .0,
        StatusCode::INSUFFICIENT_STORAGE
    );
    let (_, usage) = s
        .json(Method::GET, "/v1/usage", Some(&t), serde_json::Value::Null)
        .await;
    assert_eq!(usage["used"], 900);
}

#[tokio::test]
async fn photo_blobs_are_per_closet() {
    let s = Server::new();
    let (a, _da) = closet();
    let (c, _dc) = closet();
    let ta = token(&s.register(&a, &s.invite(10 << 20)).await.1);
    let tc = token(&s.register(&c, &s.invite(10 << 20)).await.1);
    let id = uuid::Uuid::new_v4().to_string();
    let path = format!("/v1/blobs/{id}");
    assert_eq!(
        s.raw(Method::PUT, &path, &ta, &[], b"FQP1 sealed".to_vec())
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        s.raw(Method::GET, &path, &ta, &[], vec![]).await,
        (StatusCode::OK, b"FQP1 sealed".to_vec())
    );
    assert_eq!(
        s.raw(Method::GET, &path, &tc, &[], vec![]).await.0,
        StatusCode::NOT_FOUND,
        "another closet can't read it"
    );
    assert_eq!(
        s.raw(Method::GET, "/v1/blobs/..%2Frelay.sqlite", &ta, &[], vec![])
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        s.raw(Method::DELETE, &path, &ta, &[], vec![]).await.0,
        StatusCode::NO_CONTENT
    );
    let (_, usage) = s
        .json(Method::GET, "/v1/usage", Some(&ta), serde_json::Value::Null)
        .await;
    assert_eq!(usage["used"], 0);
}

/// A friend on another closet gets a share invitation by mailbox and the package by share ID.
#[tokio::test]
async fn friend_shares_through_the_relay() {
    let s = Server::new();
    let (mut me, _d1) = closet();
    let (mut friend, _d2) = closet();
    let (stranger, _d3) = closet();
    let tm = token(&s.register(&me, &s.invite(10 << 20)).await.1);
    let tf = token(&s.register(&friend, &s.invite(10 << 20)).await.1);
    let ts = token(&s.register(&stranger, &s.invite(10 << 20)).await.1);
    me.put_item(&mut Item::new("Shared coat")).unwrap();
    let share = me
        .create_share(
            "For you",
            fq_core::store::ShareScope::Everything,
            &[friend.public_identity()],
        )
        .unwrap();
    for m in me.outgoing().unwrap() {
        match m.kind.as_str() {
            k if k.starts_with("share-key:") => {
                let path = format!("/v1/mailbox/{}", friend.device_id());
                assert_eq!(
                    s.raw(
                        Method::POST,
                        &path,
                        &tm,
                        &[("x-fq-kind", "share-key")],
                        m.body
                    )
                    .await
                    .0,
                    StatusCode::NO_CONTENT
                );
            }
            k if k.starts_with("share:") => {
                let path = format!("/v1/shares/{share}");
                let readers = friend.device_id().to_string();
                assert_eq!(
                    s.raw(
                        Method::PUT,
                        &path,
                        &tm,
                        &[("x-fq-readers", &readers)],
                        m.body
                    )
                    .await
                    .0,
                    StatusCode::NO_CONTENT
                );
            }
            _ => {}
        }
    }
    let (_, mail) = s
        .json(
            Method::GET,
            "/v1/mailbox",
            Some(&tf),
            serde_json::Value::Null,
        )
        .await;
    let msg = &mail["messages"][0];
    friend
        .accept_share(
            &me.public_identity(),
            &B64.decode(msg["body"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
    assert_eq!(
        s.raw(
            Method::DELETE,
            &format!("/v1/mailbox/{}", msg["id"]),
            &tf,
            &[],
            vec![]
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    let (st, pkg) = s
        .raw(
            Method::GET,
            &format!("/v1/shares/{share}"),
            &tf,
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        friend.receive_share_package(&pkg).unwrap().items[0].name,
        "Shared coat"
    );
    // Not a reader: nothing there.
    assert_eq!(
        s.raw(
            Method::GET,
            &format!("/v1/shares/{share}"),
            &ts,
            &[],
            vec![]
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    // Only the owner's closet can replace or delete it.
    assert_eq!(
        s.raw(
            Method::PUT,
            &format!("/v1/shares/{share}"),
            &tf,
            &[("x-fq-readers", friend.device_id())],
            vec![1]
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        s.raw(
            Method::DELETE,
            &format!("/v1/shares/{share}"),
            &tm,
            &[],
            vec![]
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        s.raw(
            Method::GET,
            &format!("/v1/shares/{share}"),
            &tf,
            &[],
            vec![]
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    // Mailboxes only take share messages.
    let path = format!("/v1/mailbox/{}", friend.device_id());
    assert_eq!(
        s.raw(Method::POST, &path, &tm, &[("x-fq-kind", "batch")], vec![1])
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn messages_survive_a_restart() {
    let s = Server::new();
    let (a, _d) = closet();
    let t = token(&s.register(&a, &s.invite(10 << 20)).await.1);
    s.raw(
        Method::POST,
        "/v1/messages",
        &t,
        &[("x-fq-kind", "batch")],
        b"sealed".to_vec(),
    )
    .await;
    let s = s.reopen();
    let (st, page) = s
        .json(
            Method::GET,
            "/v1/messages",
            Some(&t),
            serde_json::Value::Null,
        )
        .await;
    assert_eq!(st, StatusCode::OK, "tokens survive too");
    assert_eq!(page["messages"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn sign_in_is_rate_limited() {
    let s = Server::new();
    let mut last = StatusCode::OK;
    for _ in 0..40 {
        last = s
            .json(
                Method::POST,
                "/v1/auth/challenge",
                None,
                serde_json::json!({}),
            )
            .await
            .0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

// ------------------------------------------------------------------ operator page

fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn urlencode(v: &str) -> String {
    v.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

async fn operator_login(s: &Server, password: &str, code: &str) -> Option<(String, String)> {
    let req = Request::post("/admin/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form(&[
            ("username", "admin"),
            ("password", password),
            ("code", code),
        ])))
        .unwrap();
    let (st, h, _) = s.call(req).await;
    if st != StatusCode::SEE_OTHER {
        return None;
    }
    let cookie = h[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let (_, _, page) = s
        .call(
            Request::get("/admin")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let page = String::from_utf8(page).unwrap();
    let csrf = page
        .split("name=\"csrf\" value=\"")
        .nth(1)?
        .split('"')
        .next()?
        .to_owned();
    Some((cookie, csrf))
}

async fn operator_post(
    s: &Server,
    cookie: &str,
    path: &str,
    pairs: &[(&str, &str)],
) -> (StatusCode, String) {
    let req = Request::post(path)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("cookie", cookie)
        .body(Body::from(form(pairs)))
        .unwrap();
    let (st, _, body) = s.call(req).await;
    (st, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn the_operator_manages_invites_and_never_sees_closets() {
    let s = Server::new();
    assert!(operator_login(&s, "wrong", "").await.is_none());
    let (cookie, csrf) = operator_login(&s, "operator password here", "")
        .await
        .unwrap();
    // Without the CSRF token, nothing happens.
    let (st, _) = operator_post(
        &s,
        &cookie,
        "/admin/invites",
        &[("csrf", "nope"), ("label", "Sam")],
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    // A cross-origin post is refused.
    let req = Request::post("/admin/invites")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("cookie", &cookie)
        .header("origin", "https://evil.example")
        .body(Body::from(form(&[("csrf", &csrf), ("label", "Sam")])))
        .unwrap();
    assert_eq!(s.call(req).await.0, StatusCode::FORBIDDEN);
    let (st, page) = operator_post(
        &s,
        &cookie,
        "/admin/invites",
        &[
            ("csrf", &csrf),
            ("label", "Sam"),
            ("quota_mb", "64"),
            ("days", "7"),
        ],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let code = page
        .split("1.5rem\">")
        .nth(1)
        .unwrap()
        .split('<')
        .next()
        .unwrap()
        .to_owned();
    // The code from the page registers a closet.
    let (mut a, _d) = closet();
    let t = token(&s.register(&a, &code).await.1);
    let mut secret = Item::new("Secret dress");
    a.put_item(&mut secret).unwrap();
    s.raw(
        Method::POST,
        "/v1/messages",
        &t,
        &[("x-fq-kind", "batch")],
        a.seal_batch(&a.local_ops().unwrap()).unwrap(),
    )
    .await;
    let (_, _, dash) = s
        .call(
            Request::get("/admin")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let dash = String::from_utf8(dash).unwrap();
    assert!(dash.contains(&a.collection()[..8]));
    assert!(
        !dash.contains("Secret dress"),
        "the operator page can't show closet contents"
    );
    // Revoking the device from the operator page cuts it off.
    let (st, _) = operator_post(
        &s,
        &cookie,
        &format!("/admin/devices/{}/revoke", a.device_id()),
        &[("csrf", &csrf)],
    )
    .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert_eq!(
        s.json(
            Method::GET,
            "/v1/messages",
            Some(&t),
            serde_json::Value::Null
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    // Quota changes apply.
    let path = format!("/admin/collections/{}/quota", a.collection());
    operator_post(&s, &cookie, &path, &[("csrf", &csrf), ("quota_mb", "128")]).await;
    let q: i64 = s
        .state
        .db
        .lock()
        .unwrap()
        .query_row("SELECT quota FROM collections", [], |r| r.get(0))
        .unwrap();
    assert_eq!(q, 128 << 20);
}

#[tokio::test]
async fn operator_authenticator_and_password_change() {
    let s = Server::new();
    let (cookie, csrf) = operator_login(&s, "operator password here", "")
        .await
        .unwrap();
    let (_, _, page) = s
        .call(
            Request::get("/admin/totp")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let page = String::from_utf8(page).unwrap();
    let secret = page
        .split("Key: <code>")
        .nth(1)
        .unwrap()
        .split('<')
        .next()
        .unwrap()
        .to_owned();
    let t = admin_totp(&secret);
    let now = (db::now() / 1000) as u64;
    let code = t.generate(now).to_string();
    let (st, _) = operator_post(
        &s,
        &cookie,
        "/admin/totp",
        &[("csrf", &csrf), ("secret", &secret), ("code", &code)],
    )
    .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    // Now a code is needed, and each code works once.
    assert!(
        operator_login(&s, "operator password here", "")
            .await
            .is_none()
    );
    let next = t.generate(now + 30).to_string();
    assert!(
        operator_login(&s, "operator password here", &next)
            .await
            .is_some()
    );
    assert!(
        operator_login(&s, "operator password here", &next)
            .await
            .is_none(),
        "replayed code"
    );
}

#[tokio::test]
async fn changing_the_operator_password_signs_everyone_out() {
    let s = Server::new();
    let (cookie, csrf) = operator_login(&s, "operator password here", "")
        .await
        .unwrap();
    let (st, _) = operator_post(
        &s,
        &cookie,
        "/admin/password",
        &[
            ("csrf", &csrf),
            ("current", "operator password here"),
            ("new", "short"),
        ],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = operator_post(
        &s,
        &cookie,
        "/admin/password",
        &[
            ("csrf", &csrf),
            ("current", "operator password here"),
            ("new", "a brand new long password"),
        ],
    )
    .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let (st, _, _) = s
        .call(
            Request::get("/admin")
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::SEE_OTHER, "old session ended");
}

fn admin_totp(secret: &str) -> totp_rs::Totp {
    const A: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut bits, mut n, mut raw) = (0u32, 0, Vec::new());
    for ch in secret.bytes() {
        bits = (bits << 5) | A.iter().position(|a| *a == ch).unwrap() as u32;
        n += 5;
        if n >= 8 {
            n -= 8;
            raw.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    totp_rs::Builder::new().with_secret(raw).build().unwrap()
}

#[tokio::test]
async fn the_operator_account_is_created_once() {
    let s = Server::new();
    let cfg = Config {
        admin_password: "a different password now".into(),
        ..s.state.cfg.clone()
    };
    let s2 = Server {
        state: AppState::new(cfg).unwrap(),
        dir: s.dir,
    };
    assert!(
        operator_login(&s2, "operator password here", "")
            .await
            .is_some(),
        "environment changes don't overwrite it"
    );
}

#[test]
fn private_web_needs_a_strong_first_password() {
    let dir = tempfile::tempdir().unwrap();
    let weak = config(
        dir.path(),
        &[
            ("DEPLOYMENT_MODE", "private-web"),
            ("APP_ORIGIN", "https://closet.example.com"),
            ("ADMIN_PASSWORD", "fashion"),
        ],
    );
    assert!(AppState::new(weak).is_err());
}

// ------------------------------------------------------------------ 0.1.0 migration

fn legacy_server() -> Server {
    let s = Server::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/fq-core/tests/fixtures/legacy-volume");
    let data = s.state.cfg.data_dir.clone();
    std::fs::copy(fixture.join("closet.sqlite"), data.join("closet.sqlite")).unwrap();
    std::fs::create_dir_all(data.join("media")).unwrap();
    for e in std::fs::read_dir(fixture.join("media")).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), data.join("media").join(e.file_name())).unwrap();
    }
    // Give "tester" a known 0.1.0 password (the fixture's were redacted).
    let c = rusqlite::Connection::open(data.join("closet.sqlite")).unwrap();
    let v: String = c
        .query_row(
            "SELECT value FROM accounts WHERE username='tester'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&v).unwrap();
    v["salt"] = "c0ffee".into();
    v["passwordHash"] = crate::migrate::tests::NODE_HASH.into();
    c.execute(
        "UPDATE accounts SET value=? WHERE username='tester'",
        [v.to_string()],
    )
    .unwrap();
    s
}

async fn migrate(
    s: &Server,
    password: &str,
    passphrase: &str,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = Request::post("/migrate")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form(&[
            ("username", "Tester"),
            ("password", password),
            ("code", ""),
            ("passphrase", passphrase),
            ("repeat", passphrase),
        ])))
        .unwrap();
    s.call(req).await
}

#[tokio::test]
async fn a_0_1_0_account_downloads_its_closet_encrypted() {
    let s = legacy_server();
    assert!(
        s.json(Method::GET, "/v1/info", None, serde_json::Value::Null)
            .await
            .1["legacyImport"]
            .as_bool()
            .unwrap()
    );
    assert_eq!(
        migrate(&s, "wrong password", "plum orbit kettle saxophone")
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        migrate(&s, "a secure password here", "password1").await.0,
        StatusCode::BAD_REQUEST,
        "weak passphrase"
    );
    let (st, h, body) = migrate(&s, "a secure password here", "plum orbit kettle saxophone").await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        h[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("fashionablyquick-tester.fqbackup")
    );
    let (snap, _) = fq_core::backup::open(
        &body,
        fq_core::backup::Unlock::Passphrase("plum orbit kettle saxophone"),
    )
    .unwrap();
    assert_eq!(snap.items.len(), 4, "only tester's own items");
    assert_eq!(snap.photos.len(), 1);
    assert_eq!(snap.preferences.unwrap().cohesion, 75);
    // The old volume wasn't changed.
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/fq-core/tests/fixtures/legacy-volume/media");
    assert!(fixture.exists());
}

#[tokio::test]
async fn migration_is_off_without_a_legacy_volume() {
    let s = Server::new();
    let (st, _, _) = s
        .call(Request::get("/migrate").body(Body::empty()).unwrap())
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

/// Every API route in the router is described in docs/server-api.yaml.
#[test]
fn every_route_is_documented() {
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/server-api.yaml"),
    )
    .unwrap();
    let lib = include_str!("lib.rs");
    let mut prefix = "";
    let mut missing = Vec::new();
    for line in lib.lines() {
        if line.contains("let v1 = Router::new()") {
            prefix = "/v1";
        } else if line.contains("let operator = Router::new()") {
            prefix = "/admin-skip";
        } else if line.contains("Router::new()") && line.contains("nest") {
            prefix = "";
        }
        if let Some(rest) = line.trim().strip_prefix(".route(\"") {
            let path = rest.split('"').next().unwrap();
            if prefix == "/admin-skip" {
                continue;
            }
            let full = format!("{prefix}{path}");
            if !spec.contains(&format!("\n  {full}:")) {
                missing.push(full);
            }
        }
        if line.trim() == "Router::new()" {
            prefix = "";
        }
    }
    assert!(missing.is_empty(), "undocumented routes: {missing:?}");
}

#[tokio::test]
async fn self_update_is_opt_in_and_freezes_writes_while_running() {
    let s = Server::new();
    let (cookie, csrf) = operator_login(&s, "operator password here", "")
        .await
        .unwrap();
    let req = Request::get("/admin")
        .header("cookie", &cookie)
        .body(Body::empty())
        .unwrap();
    let html = String::from_utf8(s.call(req).await.2).unwrap();
    assert!(
        html.contains("docker compose pull\ndocker compose up -d"),
        "copyable commands"
    );
    assert!(html.contains("SELF_UPDATE=on") && !html.contains("Update now"));
    let (_, body) = operator_post(&s, &cookie, "/admin/update", &[("csrf", &csrf)]).await;
    assert!(body.contains("Self-update is off"));

    // While an update runs, the relay refuses writes (and says when to retry) but still reads.
    let (mut a, _da) = closet();
    let ta = token(&s.register(&a, &s.invite(50 << 20)).await.1);
    s.state
        .updating
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let mut item = Item::new("Coat");
    a.put_item(&mut item).unwrap();
    let batch = a.seal_batch(&a.local_ops().unwrap()).unwrap();
    let req = Request::post("/v1/messages")
        .header("authorization", format!("Bearer {ta}"))
        .header("x-fq-kind", "batch")
        .body(Body::from(batch))
        .unwrap();
    let (st, h, _) = s.call(req).await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(h.get("retry-after").unwrap(), "60");
    let (st, _) = s
        .json(
            Method::GET,
            "/v1/messages?after=0",
            Some(&ta),
            serde_json::Value::Null,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
}

#[tokio::test]
async fn self_update_without_a_socket_says_so() {
    let s = Server::with(&[
        ("SELF_UPDATE", "on"),
        ("DOCKER_SOCKET", "/nonexistent/docker.sock"),
    ]);
    let (cookie, _) = operator_login(&s, "operator password here", "")
        .await
        .unwrap();
    let req = Request::get("/admin")
        .header("cookie", cookie)
        .body(Body::empty())
        .unwrap();
    let html = String::from_utf8(s.call(req).await.2).unwrap();
    assert!(
        html.contains("isn&#39;t mounted") || html.contains("isn't mounted"),
        "{html}"
    );
}
