//! Database schema, versioned with SQLite's `user_version`.
//!
//! Each migration runs once, in order, inside a transaction. A database written by a newer
//! version of the app is refused rather than modified.

use rusqlite::Connection;

/// Schema migrations; index + 1 is the version each produces. Append only.
pub const MIGRATIONS: &[&str] = &[
    // 1: op log, field versions, lifecycle, materialized records, quarantine, photos.
    r#"
    CREATE TABLE meta(key TEXT PRIMARY KEY, value BLOB NOT NULL) STRICT;
    CREATE TABLE ops(
        id TEXT PRIMARY KEY, hlc TEXT NOT NULL, device TEXT NOT NULL,
        kind TEXT NOT NULL, record TEXT NOT NULL, body BLOB NOT NULL,
        local INTEGER NOT NULL, sent INTEGER NOT NULL DEFAULT 0) STRICT;
    CREATE INDEX ops_outbox ON ops(local, sent, hlc);
    CREATE TABLE field_versions(
        kind TEXT NOT NULL, record TEXT NOT NULL, field TEXT NOT NULL, op_id TEXT NOT NULL,
        hlc TEXT NOT NULL, base TEXT, value BLOB NOT NULL,
        PRIMARY KEY(kind, record, field, op_id)) STRICT;
    CREATE TABLE lifecycle(
        op_id TEXT PRIMARY KEY, kind TEXT NOT NULL, record TEXT NOT NULL,
        hlc TEXT NOT NULL, action TEXT NOT NULL CHECK(action IN ('delete', 'restore'))) STRICT;
    CREATE INDEX lifecycle_record ON lifecycle(kind, record);
    CREATE TABLE records(
        kind TEXT NOT NULL, id TEXT NOT NULL, deleted INTEGER NOT NULL, data BLOB NOT NULL,
        PRIMARY KEY(kind, id)) STRICT;
    CREATE TABLE quarantine(
        id TEXT PRIMARY KEY, sender TEXT NOT NULL, body BLOB NOT NULL,
        reason TEXT NOT NULL, received_ms INTEGER NOT NULL) STRICT;
    CREATE TABLE photos(
        id TEXT PRIMARY KEY, item_id TEXT NOT NULL, variant TEXT NOT NULL,
        sha256 TEXT NOT NULL, bytes INTEGER NOT NULL) STRICT;
    "#,
    // 2: outgoing relay messages (key updates, share packages) and shares received from friends.
    r#"
    CREATE TABLE messages(
        id TEXT PRIMARY KEY, kind TEXT NOT NULL, body BLOB NOT NULL,
        created_ms INTEGER NOT NULL, sent INTEGER NOT NULL DEFAULT 0) STRICT;
    CREATE TABLE received_shares(share_id TEXT PRIMARY KEY, data BLOB NOT NULL) STRICT;
    "#,
    // 3: encrypted photos stored in the database where there is no file system (the browser).
    r#"
    CREATE TABLE media_blobs(id TEXT PRIMARY KEY, data BLOB NOT NULL) STRICT;
    "#,
];

/// Why the schema couldn't be brought up to date.
#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    /// Written by a newer FashionablyQuick.
    #[error(
        "this closet was saved by a newer version of FashionablyQuick (schema {found}, this version knows {known})"
    )]
    Newer {
        /// Version in the file.
        found: u32,
        /// Newest version this build knows.
        known: u32,
    },
    /// SQLite failed.
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

/// The schema version this build writes.
pub fn latest() -> u32 {
    MIGRATIONS.len() as u32
}

/// Brings the database up to [`latest`]. Returns the version it started at.
pub fn migrate(conn: &mut Connection) -> Result<u32, MigrationError> {
    let found: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if found > latest() {
        return Err(MigrationError::Newer {
            found,
            known: latest(),
        });
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_once_and_refuses_newer() {
        let mut c = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut c).unwrap(), 0);
        assert_eq!(migrate(&mut c).unwrap(), latest(), "second run is a no-op");
        c.pragma_update(None, "user_version", latest() + 1).unwrap();
        assert!(matches!(migrate(&mut c), Err(MigrationError::Newer { .. })));
    }
}
