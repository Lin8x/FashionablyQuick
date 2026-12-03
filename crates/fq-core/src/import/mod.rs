//! One-time imports from the 0.1.0 server app.
//!
//! - [`v0`]: JSON v0 exports (`fashionablyquick-backup.json` from Settings > Data, or the gzipped
//!   `fashionablyquick-collection.json.gz` from Settings > Backups). Strict, as 0.1.0's restore
//!   was: anything invalid stops the import.
//! - [`legacy_sqlite`]: the 0.1.0 Docker volume (`closet.sqlite` and `media/`), read-only.
//!   Lenient: a record that can't be used is skipped and listed with the reason.
//!
//! Both split records by owner account, since a 0.1.0 server held several people's closets and
//! the new app gives each person their own. Account credentials, sessions, sharing grants and
//! cloud settings are never read into the result.

pub mod v0;

#[cfg(feature = "sqlite")]
pub mod legacy_sqlite;

use crate::backup::{Snapshot, SnapshotPhoto};
use crate::domain::generate::GenerationRequest;
use crate::domain::{Item, MissingItem, Outfit, Profile, WearEvent};
use serde_json::Value;
use sha2::Digest;
use std::collections::BTreeMap;

/// The PNG signature; 0.1.0 stored every original as PNG.
pub const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Most records of one kind accepted from 0.1.0 (its own export limit).
pub const MAX_RECORDS: usize = 10_000;
/// Most photos.
pub const MAX_MEDIA: usize = 10_000;
/// Largest total photo data, 1 GiB.
pub const MAX_MEDIA_BYTES: usize = 1024 * 1024 * 1024;

/// Why an import failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ImportError {
    /// Not a file this importer understands.
    #[error("not a FashionablyQuick 0.1.0 export: {0}")]
    Format(&'static str),
    /// A record is invalid (strict imports).
    #[error("invalid {kind} {id}: {reason}")]
    Record {
        /// Record kind.
        kind: String,
        /// Record ID.
        id: String,
        /// What's wrong.
        reason: String,
    },
    /// A file couldn't be read.
    #[error("couldn't read {0}")]
    Io(String),
}

/// A record that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Record kind.
    pub kind: String,
    /// Record ID.
    pub id: String,
    /// Plain-language reason.
    pub reason: String,
}

/// One 0.1.0 account's closet, ready to merge into a new local closet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AccountImport {
    /// The 0.1.0 account ID, if known.
    pub owner_id: Option<String>,
    /// Its username, if known.
    pub username: Option<String>,
    /// The closet.
    pub snapshot: Snapshot,
    /// Records left out (lenient imports only).
    pub skipped: Vec<Skipped>,
}

/// Looks up a photo by ID: its bytes and, if the source recorded one, its SHA-256.
type MediaLookup<'a> = dyn Fn(&str) -> Option<(Vec<u8>, Option<String>)> + 'a;

#[derive(Default)]
struct Raw {
    items: Vec<Value>,
    outfits: Vec<Value>,
    profiles: Vec<Value>,
    wear: Vec<Value>,
}

fn owner_of(v: &Value) -> Option<String> {
    v.get("ownerId").and_then(Value::as_str).map(str::to_owned)
}

fn id_of(v: &Value) -> String {
    v.get("id")
        .and_then(Value::as_str)
        .unwrap_or("(no id)")
        .to_owned()
}

/// Turns raw 0.1.0 records into per-owner snapshots. `media` returns a photo's bytes and, if
/// known, its expected SHA-256. In strict mode the first problem is an error; otherwise records
/// are skipped and listed.
fn convert(
    raw: Raw,
    media: &MediaLookup<'_>,
    preferences: &dyn Fn(&str) -> Option<Value>,
    usernames: &BTreeMap<String, String>,
    strict: bool,
) -> Result<Vec<AccountImport>, ImportError> {
    let mut owners: BTreeMap<Option<String>, AccountImport> = BTreeMap::new();
    let fail = |acc: &mut AccountImport,
                kind: &str,
                id: String,
                reason: String|
     -> Result<(), ImportError> {
        if strict {
            return Err(ImportError::Record {
                kind: kind.into(),
                id,
                reason,
            });
        }
        acc.skipped.push(Skipped {
            kind: kind.into(),
            id,
            reason,
        });
        Ok(())
    };
    let mut media_bytes = 0usize;
    for v in raw.items {
        let owner = owner_of(&v);
        let acc = owners
            .entry(owner.clone())
            .or_insert_with(|| AccountImport {
                owner_id: owner.clone(),
                ..Default::default()
            });
        let id = id_of(&v);
        let mut item: Item = match serde_json::from_value(v) {
            Ok(i) => i,
            Err(e) => {
                fail(acc, "item", id, format!("unreadable: {e}"))?;
                continue;
            }
        };
        let mut kept = Vec::new();
        for p in std::mem::take(&mut item.photos) {
            match media(&p.id) {
                Some((bytes, sha)) => {
                    if !bytes.starts_with(PNG_MAGIC) {
                        fail(acc, "photo", p.id.clone(), "not a PNG image".into())?;
                        continue;
                    }
                    if let Some(want) = sha
                        && hex::encode(sha2::Sha256::digest(&bytes)) != want
                    {
                        fail(acc, "photo", p.id.clone(), "checksum doesn't match".into())?;
                        continue;
                    }
                    media_bytes += bytes.len();
                    if media_bytes > MAX_MEDIA_BYTES {
                        return Err(ImportError::Format("more than 1 GiB of photos"));
                    }
                    acc.snapshot.photos.push(SnapshotPhoto {
                        id: p.id.clone(),
                        item_id: item.id.clone(),
                        variant: "original".into(),
                        bytes,
                    });
                    kept.push(p);
                }
                None => fail(
                    acc,
                    "photo",
                    p.id.clone(),
                    "the photo file is missing".into(),
                )?,
            }
        }
        item.photos = kept;
        if let Err(e) = item.normalize_and_validate() {
            fail(acc, "item", item.id.clone(), e.to_string())?;
            acc.snapshot.photos.retain(|p| p.item_id != item.id);
            continue;
        }
        acc.snapshot.items.push(item);
    }
    for v in raw.outfits {
        let owner = owner_of(&v);
        let acc = owners
            .entry(owner.clone())
            .or_insert_with(|| AccountImport {
                owner_id: owner.clone(),
                ..Default::default()
            });
        let id = id_of(&v);
        let mut outfit: Outfit = match serde_json::from_value(v) {
            Ok(o) => o,
            Err(e) => {
                fail(acc, "outfit", id, format!("unreadable: {e}"))?;
                continue;
            }
        };
        let known: std::collections::HashSet<&str> =
            acc.snapshot.items.iter().map(|i| i.id.as_str()).collect();
        let (present, missing): (Vec<String>, Vec<String>) = outfit
            .item_ids
            .iter()
            .cloned()
            .partition(|i| known.contains(i.as_str()));
        if !missing.is_empty() {
            if strict {
                return Err(ImportError::Record {
                    kind: "outfit".into(),
                    id: outfit.id,
                    reason: "references a missing item".into(),
                });
            }
            // Keep the outfit; note the pieces it can no longer show.
            for m in missing {
                if !outfit.missing_items.iter().any(|x| x.id == m) {
                    outfit.missing_items.push(MissingItem {
                        id: m,
                        name: "Item not found in the old closet".into(),
                    });
                }
            }
            outfit.item_ids = present;
        }
        if let Err(e) = outfit.normalize_and_validate() {
            fail(acc, "outfit", outfit.id.clone(), e.to_string())?;
            continue;
        }
        acc.snapshot.outfits.push(outfit);
    }
    for v in raw.wear {
        let owner = owner_of(&v);
        let acc = owners
            .entry(owner.clone())
            .or_insert_with(|| AccountImport {
                owner_id: owner.clone(),
                ..Default::default()
            });
        let id = id_of(&v);
        match serde_json::from_value::<WearEvent>(v) {
            Ok(w) => match w.validate() {
                Ok(()) => acc.snapshot.wear.push(w),
                Err(e) => fail(acc, "wear", id, e.to_string())?,
            },
            Err(e) => fail(acc, "wear", id, format!("unreadable: {e}"))?,
        }
    }
    for v in raw.profiles {
        let owner = owner_of(&v);
        let acc = owners
            .entry(owner.clone())
            .or_insert_with(|| AccountImport {
                owner_id: owner.clone(),
                ..Default::default()
            });
        let id = id_of(&v);
        match serde_json::from_value::<Profile>(v) {
            Ok(p) => match p.validate() {
                Ok(()) => acc.snapshot.profile = Some(p),
                Err(e) => fail(acc, "profile", id, e.to_string())?,
            },
            Err(e) => fail(acc, "profile", id, format!("unreadable: {e}"))?,
        }
    }
    let mut out: Vec<AccountImport> = owners.into_values().collect();
    for acc in &mut out {
        if let Some(owner) = &acc.owner_id {
            acc.username = usernames.get(owner).cloned();
            if let Some(v) = preferences(owner) {
                match serde_json::from_value::<GenerationRequest>(v) {
                    Ok(p) if p.validate().is_ok() => acc.snapshot.preferences = Some(p),
                    _ => fail(
                        acc,
                        "preferences",
                        owner.clone(),
                        "unreadable generation preferences".into(),
                    )?,
                }
            }
        }
        crate::backup::validate(&acc.snapshot).map_err(|e| ImportError::Record {
            kind: "closet".into(),
            id: acc.owner_id.clone().unwrap_or_default(),
            reason: e.to_string(),
        })?;
    }
    Ok(out)
}
