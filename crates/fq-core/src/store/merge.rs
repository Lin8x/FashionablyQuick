//! Snapshots, backups and merge restore for a replica.
//!
//! Restore is merge-only, as in 0.1.0: records that don't exist are created, identical ones are
//! skipped, and records that exist with different content are listed as conflicts and left as
//! they are. Preview first, then apply the same plan. Re-running an import is harmless: what
//! was already imported is skipped.

use super::{Replica, StoreError};
use crate::backup::{self, SlotKey, Snapshot, SnapshotPhoto};
use crate::crypto::SecretKey;
use rusqlite::params;

/// What a merge will do (or did).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// Items added.
    pub items: usize,
    /// Outfits added.
    pub outfits: usize,
    /// Wear events added.
    pub wear: usize,
    /// Photos added.
    pub photos: usize,
    /// The profile was added (there was none).
    pub profile: bool,
    /// Preferences were added (there were none).
    pub preferences: bool,
    /// Records already here with the same content.
    pub identical: usize,
    /// Records already here with different content, kept as they are: (kind, ID).
    pub conflicts: Vec<(String, String)>,
}

impl Replica {
    /// The key automatic backups are encrypted with. Derived from the collection key, so any
    /// paired device can open them.
    pub fn backup_key(&self) -> SecretKey {
        self.keys
            .current()
            .derive(b"fashionablyquick backup key v1")
    }

    /// Backup keys of every key generation, newest first: an older automatic backup opens with
    /// the key that was current when it was made.
    pub fn backup_keys(&self) -> Vec<SecretKey> {
        let mut all: Vec<(u32, SecretKey)> = self
            .keys
            .all()
            .map(|(e, k)| (e, k.derive(b"fashionablyquick backup key v1")))
            .collect();
        all.sort_by_key(|k| std::cmp::Reverse(k.0));
        all.into_iter().map(|(_, k)| k).collect()
    }

    fn exists(&self, kind: &str, id: &str) -> Result<bool, StoreError> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM records WHERE kind=? AND id=?",
            params![kind, id],
            |r| r.get::<_, i64>(0),
        )? > 0)
    }

    /// The whole closet (not deleted records), with photos.
    pub fn snapshot(&self) -> Result<Snapshot, StoreError> {
        let items = self.items()?;
        let mut photos = Vec::new();
        for item in &items {
            for (id, variant) in self.photos_of(&item.id)? {
                photos.push(SnapshotPhoto {
                    bytes: self.photo(&id)?,
                    id,
                    item_id: item.id.clone(),
                    variant,
                });
            }
        }
        let saved_profile = !self.typed::<crate::domain::Profile>("profile")?.is_empty();
        let saved_prefs = !self
            .typed::<crate::domain::generate::GenerationRequest>("preferences")?
            .is_empty();
        Ok(Snapshot {
            items,
            outfits: self.outfits()?,
            profile: if saved_profile {
                Some(self.profile()?)
            } else {
                None
            },
            wear: self.wear_events()?,
            preferences: if saved_prefs {
                Some(self.preferences()?)
            } else {
                None
            },
            photos,
        })
    }

    /// An encrypted backup of the whole closet, openable with the backup key and, if given, a
    /// recovery passphrase.
    pub fn backup(&self, passphrase: Option<SlotKey<'_>>) -> Result<Vec<u8>, StoreError> {
        let key = self.backup_key();
        let mut slots = vec![SlotKey::Key(&key)];
        slots.extend(passphrase);
        backup::seal(&self.snapshot()?, &slots, self.now()).map_err(|e| match e {
            backup::BackupError::Crypto(c) => StoreError::Crypto(c),
            _ => StoreError::Damaged("backup"),
        })
    }

    /// Merges a snapshot (from a backup or an import). With `apply` false, only reports what
    /// would happen.
    pub fn merge_snapshot(&mut self, s: &Snapshot, apply: bool) -> Result<MergeReport, StoreError> {
        backup::validate(s).map_err(|_| StoreError::Damaged("snapshot"))?;
        let mut r = MergeReport::default();
        let mut imported_items = std::collections::HashSet::new();
        for item in &s.items {
            if self.exists("item", &item.id)? {
                match self.item(&item.id)? {
                    Some(current) if current == *item => r.identical += 1,
                    _ => r.conflicts.push(("item".into(), item.id.clone())),
                }
                continue;
            }
            r.items += 1;
            imported_items.insert(item.id.clone());
            if apply {
                self.put_item(&mut item.clone())?;
            }
        }
        for o in &s.outfits {
            if self.exists("outfit", &o.id)? {
                match self.outfits()?.into_iter().find(|x| x.id == o.id) {
                    Some(current) if current == *o => r.identical += 1,
                    _ => r.conflicts.push(("outfit".into(), o.id.clone())),
                }
                continue;
            }
            r.outfits += 1;
            if apply {
                self.put_outfit(&mut o.clone())?;
            }
        }
        for w in &s.wear {
            if self.exists("wear", &w.id)? {
                match self.wear_events()?.into_iter().find(|x| x.id == w.id) {
                    Some(current) if current == *w => r.identical += 1,
                    _ => r.conflicts.push(("wear".into(), w.id.clone())),
                }
                continue;
            }
            r.wear += 1;
            if apply {
                self.put_wear(w)?;
            }
        }
        if let Some(p) = &s.profile {
            if self.exists("profile", "profile")? {
                if self.profile()? == *p {
                    r.identical += 1;
                } else {
                    r.conflicts.push(("profile".into(), "profile".into()));
                }
            } else {
                r.profile = true;
                if apply {
                    self.put_profile(p)?;
                }
            }
        }
        if let Some(p) = &s.preferences {
            if self.exists("preferences", "generation")? {
                if self.preferences()? == *p {
                    r.identical += 1;
                } else {
                    r.conflicts
                        .push(("preferences".into(), "generation".into()));
                }
            } else {
                r.preferences = true;
                if apply {
                    self.put_preferences(p)?;
                }
            }
        }
        for p in &s.photos {
            let known: i64 =
                self.conn
                    .query_row("SELECT COUNT(*) FROM photos WHERE id=?", [&p.id], |row| {
                        row.get(0)
                    })?;
            if known > 0
                || !(imported_items.contains(&p.item_id) || self.exists("item", &p.item_id)?)
            {
                continue;
            }
            r.photos += 1;
            if apply {
                self.put_photo_with_id(&p.id, &p.item_id, &p.variant, &p.bytes)?;
            }
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Replica;
    use crate::backup::{self, SlotKey, Unlock};
    use crate::crypto::SecretKey;
    use crate::crypto::passphrase::KdfParams;
    use crate::domain::Item;

    fn replica() -> (Replica, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (
            Replica::create(dir.path(), &SecretKey::generate().unwrap(), "test").unwrap(),
            dir,
        )
    }

    #[test]
    fn backup_and_restore_into_a_new_closet() {
        let (mut a, _d1) = replica();
        let mut item = Item::new("Linen shirt");
        a.put_item(&mut item).unwrap();
        let photo = a
            .put_photo(&item.id, "original", b"\x89PNG\r\n\x1a\nfake")
            .unwrap();
        let b = a
            .backup(Some(SlotKey::Passphrase(
                "long recovery phrase",
                KdfParams::testing(),
            )))
            .unwrap();
        let (snapshot, _) = backup::open(&b, Unlock::Passphrase("long recovery phrase")).unwrap();
        let (mut fresh, _d2) = replica();
        let preview = fresh.merge_snapshot(&snapshot, false).unwrap();
        assert_eq!((preview.items, preview.photos), (1, 1));
        assert!(fresh.items().unwrap().is_empty(), "preview changes nothing");
        assert_eq!(fresh.merge_snapshot(&snapshot, true).unwrap(), preview);
        assert_eq!(fresh.items().unwrap(), vec![item]);
        assert_eq!(fresh.photo(&photo).unwrap(), b"\x89PNG\r\n\x1a\nfake");
        // Again: everything is already there.
        let again = fresh.merge_snapshot(&snapshot, true).unwrap();
        assert_eq!((again.items, again.photos, again.identical), (0, 0, 1));
    }

    #[test]
    fn the_backup_key_opens_automatic_backups_on_any_paired_device() {
        let (a, _d) = replica();
        let b = a.backup(None).unwrap();
        assert!(backup::open(&b, Unlock::Key(&a.backup_key())).is_ok());
        let (other, _d2) = replica();
        assert!(
            backup::open(&b, Unlock::Key(&other.backup_key())).is_err(),
            "another closet's key doesn't open it"
        );
    }

    #[test]
    fn existing_records_are_never_replaced() {
        let (mut a, _d) = replica();
        let mut item = Item::new("Shirt");
        a.put_item(&mut item).unwrap();
        let mut snap = a.snapshot().unwrap();
        snap.items[0].name = "Renamed in the backup".into();
        let r = a.merge_snapshot(&snap, true).unwrap();
        assert_eq!(r.conflicts, vec![("item".to_string(), item.id.clone())]);
        assert_eq!(a.item(&item.id).unwrap().unwrap().name, "Shirt");
    }
}
