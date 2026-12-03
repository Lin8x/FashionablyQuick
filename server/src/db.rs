//! The relay's own database (`relay.sqlite` in `DATA_DIR`). It holds ciphertext, public keys and
//! bookkeeping, never a closet in readable form.

use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Schema migrations; index + 1 is the version. Append only.
const MIGRATIONS: &[&str] = &[
    r#"
    CREATE TABLE operator(
        id INTEGER PRIMARY KEY CHECK(id = 1), username TEXT NOT NULL,
        password TEXT NOT NULL, totp_secret TEXT, totp_last INTEGER) STRICT;
    CREATE TABLE operator_sessions(token_hash TEXT PRIMARY KEY, csrf TEXT NOT NULL, expires INTEGER NOT NULL) STRICT;
    CREATE TABLE invites(
        code_hash TEXT PRIMARY KEY, label TEXT NOT NULL, quota INTEGER NOT NULL,
        created INTEGER NOT NULL, expires INTEGER NOT NULL, used_by TEXT, revoked INTEGER NOT NULL DEFAULT 0) STRICT;
    CREATE TABLE collections(
        id TEXT PRIMARY KEY, quota INTEGER NOT NULL, used INTEGER NOT NULL DEFAULT 0,
        created INTEGER NOT NULL, label TEXT NOT NULL DEFAULT '') STRICT;
    CREATE TABLE devices(
        id TEXT PRIMARY KEY, collection TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        public BLOB NOT NULL, created INTEGER NOT NULL, last_seen INTEGER NOT NULL,
        revoked INTEGER NOT NULL DEFAULT 0) STRICT;
    CREATE INDEX devices_collection ON devices(collection);
    CREATE TABLE tokens(hash TEXT PRIMARY KEY, device TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE, expires INTEGER NOT NULL) STRICT;
    CREATE TABLE challenges(nonce TEXT PRIMARY KEY, expires INTEGER NOT NULL) STRICT;
    CREATE TABLE messages(
        seq INTEGER PRIMARY KEY AUTOINCREMENT, collection TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        sender TEXT NOT NULL, kind TEXT NOT NULL, body BLOB NOT NULL, created INTEGER NOT NULL) STRICT;
    CREATE INDEX messages_collection ON messages(collection, seq);
    CREATE TABLE blobs(
        collection TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE, id TEXT NOT NULL,
        size INTEGER NOT NULL, created INTEGER NOT NULL, PRIMARY KEY(collection, id)) STRICT;
    CREATE TABLE mailbox(
        id INTEGER PRIMARY KEY AUTOINCREMENT, recipient TEXT NOT NULL, sender TEXT NOT NULL,
        kind TEXT NOT NULL, body BLOB NOT NULL, created INTEGER NOT NULL) STRICT;
    CREATE INDEX mailbox_recipient ON mailbox(recipient, id);
    CREATE TABLE shares(
        id TEXT PRIMARY KEY, collection TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        readers TEXT NOT NULL, package BLOB NOT NULL, updated INTEGER NOT NULL) STRICT;
    CREATE TABLE migration_codes(account TEXT NOT NULL, code TEXT NOT NULL, PRIMARY KEY(account, code)) STRICT;
"#,
    r#"
    CREATE TABLE settings(key TEXT PRIMARY KEY, value BLOB NOT NULL) STRICT;
    CREATE TABLE push_subscriptions(
        device TEXT PRIMARY KEY REFERENCES devices(id) ON DELETE CASCADE,
        endpoint TEXT NOT NULL, created INTEGER NOT NULL, last_push INTEGER NOT NULL DEFAULT 0) STRICT;
"#,
];

/// The shared database handle.
pub type Db = Arc<Mutex<Connection>>;

/// Opens (and migrates) the relay database.
pub fn open(dir: &Path) -> Result<Db, rusqlite::Error> {
    std::fs::create_dir_all(dir)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let path = dir.join("relay.sqlite");
    let mut conn = Connection::open(&path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA synchronous=NORMAL;")?;
    migrate(&mut conn)?;
    Ok(Arc::new(Mutex::new(conn)))
}

fn migrate(conn: &mut Connection) -> Result<(), rusqlite::Error> {
    let found: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let found = found as usize;
    if found > MIGRATIONS.len() {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "relay.sqlite was written by a newer FashionablyQuick server (schema {found})"
        )));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(found) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

/// Milliseconds since the Unix epoch.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// SHA-256 as hex (for storing tokens and invite codes, never the values themselves).
pub fn hash(v: &str) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(v.as_bytes()))
}

/// A random token: 32 bytes as URL-safe base64.
pub fn token() -> String {
    use base64::Engine as _;
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system random number generator failed");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// Removes expired tokens, challenges and operator sessions.
pub fn sweep(conn: &Connection) -> Result<(), rusqlite::Error> {
    let t = now();
    conn.execute("DELETE FROM tokens WHERE expires < ?", [t])?;
    conn.execute("DELETE FROM challenges WHERE expires < ?", [t])?;
    conn.execute("DELETE FROM operator_sessions WHERE expires < ?", [t])?;
    Ok(())
}
