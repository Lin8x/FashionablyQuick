//! The 0.1.0 Docker volume: `closet.sqlite` plus `media/<photo id>.png`.
//!
//! Opened read-only; nothing in the old volume is changed. Stop the 0.1.0 container first so
//! the database isn't being written while it's read. Only closet records are read: items,
//! outfits, profiles, wear history and generation preferences. Accounts are read for their IDs
//! and usernames only.

use super::{AccountImport, ImportError, Raw, convert};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Reads a 0.1.0 data directory (the `closet` volume's contents).
pub fn read(data_dir: &Path) -> Result<Vec<AccountImport>, ImportError> {
    let db_path = data_dir.join("closet.sqlite");
    if !db_path.exists() {
        return Err(ImportError::Format("no closet.sqlite in that folder"));
    }
    let conn = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| ImportError::Io(format!("closet.sqlite: {e}")))?;
    let err = |e: rusqlite::Error| ImportError::Io(format!("closet.sqlite: {e}"));
    let has_table = |name: &str| -> Result<bool, ImportError> {
        conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
            [name],
            |_| Ok(()),
        )
        .optional()
        .map(|r| r.is_some())
        .map_err(err)
    };
    if !has_table("records")? {
        return Err(ImportError::Format("closet.sqlite has no records table"));
    }
    let mut raw = Raw::default();
    {
        let mut stmt = conn
            .prepare("SELECT kind, value FROM records WHERE kind IN ('item','outfit','profile','wear') ORDER BY rowid")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        for row in rows {
            let (kind, value) = row.map_err(err)?;
            let Ok(v) = serde_json::from_str::<Value>(&value) else {
                continue;
            };
            match kind.as_str() {
                "item" => raw.items.push(v),
                "outfit" => raw.outfits.push(v),
                "profile" => raw.profiles.push(v),
                _ => raw.wear.push(v),
            }
        }
    }
    let mut usernames = BTreeMap::new();
    if has_table("accounts")? {
        let mut stmt = conn
            .prepare("SELECT id, username FROM accounts")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        for row in rows {
            let (id, username) = row.map_err(err)?;
            usernames.insert(id, username);
        }
    }
    let mut prefs = BTreeMap::new();
    if has_table("settings")? {
        let mut stmt = conn
            .prepare("SELECT key, value FROM settings WHERE key LIKE 'generation:%'")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        for row in rows {
            let (key, value) = row.map_err(err)?;
            if let Ok(v) = serde_json::from_str::<Value>(&value) {
                prefs.insert(key.trim_start_matches("generation:").to_owned(), v);
            }
        }
    }
    let media_dir = data_dir.join("media");
    let media = |id: &str| -> Option<(Vec<u8>, Option<String>)> {
        if uuid::Uuid::parse_str(id).is_err() {
            return None; // never build a path from anything but a UUID
        }
        std::fs::read(media_dir.join(format!("{id}.png")))
            .ok()
            .map(|b| (b, None))
    };
    convert(
        raw,
        &media,
        &|owner| prefs.get(owner).cloned(),
        &usernames,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy-volume")
    }

    #[test]
    fn reads_a_real_0_1_0_volume() {
        let accounts = read(&volume()).unwrap();
        assert_eq!(accounts.len(), 2);
        let tester = accounts
            .iter()
            .find(|a| a.username.as_deref() == Some("tester"))
            .unwrap();
        assert_eq!(tester.snapshot.items.len(), 4);
        assert_eq!(tester.snapshot.photos.len(), 1);
        assert_eq!(tester.snapshot.outfits[0].item_ids.len(), 3);
        let prefs = tester.snapshot.preferences.as_ref().unwrap();
        assert_eq!(prefs.cohesion, 75);
        assert_eq!(prefs.pieces, 4);
        assert_eq!(
            tester.snapshot.profile.as_ref().unwrap().measurements["height"],
            178.0
        );
        assert!(tester.skipped.is_empty(), "{:?}", tester.skipped);
        let friend = accounts
            .iter()
            .find(|a| a.username.as_deref() == Some("friend"))
            .unwrap();
        assert_eq!(friend.snapshot.items[0].name, "Green scarf");
    }

    #[test]
    fn nothing_from_accounts_or_sessions_comes_through() {
        let accounts = read(&volume()).unwrap();
        let dump = format!("{accounts:?}");
        for word in ["redacted-for-fixture", "passwordHash", "salt", "csrf"] {
            assert!(!dump.contains(word), "{word} leaked into the import");
        }
    }

    #[test]
    fn missing_photos_and_items_are_listed_not_silently_dropped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::copy(
            volume().join("closet.sqlite"),
            dir.path().join("closet.sqlite"),
        )
        .unwrap();
        // No media folder, and one item removed so the outfit points at nothing.
        let conn = Connection::open(dir.path().join("closet.sqlite")).unwrap();
        conn.execute(
            "DELETE FROM records WHERE kind='item' AND value LIKE '%Dark jeans%'",
            [],
        )
        .unwrap();
        drop(conn);
        let accounts = read(dir.path()).unwrap();
        let tester = accounts
            .iter()
            .find(|a| a.username.as_deref() == Some("tester"))
            .unwrap();
        assert!(
            tester
                .skipped
                .iter()
                .any(|s| s.kind == "photo" && s.reason.contains("missing"))
        );
        let outfit = &tester.snapshot.outfits[0];
        assert_eq!(outfit.item_ids.len(), 2);
        assert_eq!(
            outfit.missing_items.len(),
            1,
            "the removed piece is noted on the outfit"
        );
        assert!(
            tester
                .snapshot
                .items
                .iter()
                .find(|i| i.name == "Linen shirt")
                .unwrap()
                .photos
                .is_empty()
        );
    }

    #[test]
    fn the_old_volume_is_not_modified() {
        let path = volume().join("closet.sqlite");
        let before = std::fs::read(&path).unwrap();
        read(&volume()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn a_folder_without_a_closet_is_refused() {
        assert!(matches!(
            read(&std::env::temp_dir().join("no-such-closet-here")),
            Err(ImportError::Format(_))
        ));
    }

    #[test]
    fn imported_closets_merge_into_a_new_replica() {
        let accounts = read(&volume()).unwrap();
        let tester = accounts
            .iter()
            .find(|a| a.username.as_deref() == Some("tester"))
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut r = crate::store::Replica::create(
            dir.path(),
            &crate::crypto::SecretKey::generate().unwrap(),
            "laptop",
        )
        .unwrap();
        let report = r.merge_snapshot(&tester.snapshot, true).unwrap();
        assert_eq!(
            (report.items, report.outfits, report.wear, report.photos),
            (4, 1, 1, 1)
        );
        assert!(report.profile && report.preferences);
        let shirt = r
            .items()
            .unwrap()
            .into_iter()
            .find(|i| i.name == "Linen shirt")
            .unwrap();
        assert!(
            r.photo(&shirt.photos[0].id)
                .unwrap()
                .starts_with(super::super::PNG_MAGIC)
        );
        assert_eq!(r.preferences().unwrap().cohesion, 75);
    }
}
