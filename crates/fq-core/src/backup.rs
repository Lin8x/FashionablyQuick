//! Encrypted backups of a whole closet.
//!
//! ```text
//! "FQB1" | format version (1) | slot count | slots... | body
//! slot   = type (u8) | length (u16 BE) | data
//!   type 1, passphrase: Argon2id parameters (12) | salt (16) | file key wrapped by the derived key
//!   type 2, key:        file key wrapped by a stored key (its key ID is in the envelope header)
//! body   = envelope under the file key; associated data = every byte before the body
//! plain  = zstd( u32 BE manifest length | manifest JSON | photo bytes in manifest order )
//! ```
//!
//! Each backup has a fresh random file key. Slots let the same file open with a recovery
//! passphrase (when every device is lost) or with the closet's backup key (any paired device,
//! for automatic backups). Changing any header byte, slot or the body makes it fail to open.
//! Opening checks limits, record validity, references and every photo's SHA-256 before anything
//! is restored.

use crate::crypto::passphrase::{self, KdfParams, SALT_LEN};
use crate::crypto::{CryptoError, KeyId, SecretKey, envelope, keys, random_array};
use crate::domain::generate::GenerationRequest;
use crate::domain::{Item, Outfit, Profile, ValidationErrors, WearEvent};
use serde::{Deserialize, Serialize};
use sha2::Digest;

/// Magic at the start of a backup file.
pub const MAGIC: &[u8; 4] = b"FQB1";
/// Backup format version this build writes.
pub const VERSION: u8 = 1;
/// Manifest format name.
pub const FORMAT: &str = "fashionablyquick-backup";
/// Largest decompressed backup accepted (bounds compression bombs).
pub const MAX_PLAINTEXT: usize = 1024 * 1024 * 1024;
/// Most records of each kind.
pub const MAX_RECORDS: usize = 100_000;
/// Most photos.
pub const MAX_PHOTOS: usize = 100_000;
/// Most key slots.
pub const MAX_SLOTS: usize = 8;

/// A photo in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPhoto {
    /// Photo ID (UUID).
    pub id: String,
    /// Item it belongs to.
    pub item_id: String,
    /// `original` or `cutout`.
    pub variant: String,
    /// Image bytes.
    pub bytes: Vec<u8>,
}

/// The logical contents of a closet: what backups, imports and exports carry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    /// Items.
    pub items: Vec<Item>,
    /// Outfits.
    pub outfits: Vec<Outfit>,
    /// Body-measurement profile, if one was saved.
    pub profile: Option<Profile>,
    /// Wear history.
    pub wear: Vec<WearEvent>,
    /// Generation preferences, if saved.
    pub preferences: Option<GenerationRequest>,
    /// Photos.
    pub photos: Vec<SnapshotPhoto>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestPhoto {
    id: String,
    item_id: String,
    variant: String,
    bytes: u64,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: String,
    version: u8,
    app_version: String,
    created_ms: u64,
    items: Vec<Item>,
    outfits: Vec<Outfit>,
    profile: Option<Profile>,
    wear: Vec<WearEvent>,
    preferences: Option<GenerationRequest>,
    photos: Vec<ManifestPhoto>,
}

/// Why a backup couldn't be made or opened.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BackupError {
    /// Wrong passphrase or key, or the file was changed.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// None of the file's slots can be opened with what was given.
    #[error("this backup can't be opened with that passphrase or key")]
    NoMatchingSlot,
    /// Not a backup, or damaged.
    #[error("not a valid FashionablyQuick backup: {0}")]
    Invalid(&'static str),
    /// A record inside failed validation.
    #[error(transparent)]
    Record(#[from] ValidationErrors),
    /// Made by a newer FashionablyQuick.
    #[error("this backup was made by a newer version of FashionablyQuick (format {0})")]
    Newer(u8),
}

/// A way to protect a new backup.
pub enum SlotKey<'a> {
    /// A recovery passphrase (Argon2id with these parameters).
    Passphrase(&'a str, KdfParams),
    /// A key already derived from a passphrase (so scheduled backups needn't ask for it).
    Derived {
        /// The derived key.
        key: &'a SecretKey,
        /// Parameters it was derived with.
        params: KdfParams,
        /// Salt it was derived with.
        salt: [u8; SALT_LEN],
    },
    /// A stored key, such as the closet's backup key.
    Key(&'a SecretKey),
}

/// A way to open a backup.
pub enum Unlock<'a> {
    /// The recovery passphrase.
    Passphrase(&'a str),
    /// A stored key.
    Key(&'a SecretKey),
}

/// What the header says, readable without any key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotInfo {
    /// Opens with a passphrase; derivation needs these parameters.
    Passphrase(KdfParams),
    /// Opens with the key with this ID.
    Key(KeyId),
}

const SLOT_PASSPHRASE: u8 = 1;
const SLOT_KEY: u8 = 2;

fn wrap_purpose() -> &'static str {
    "backup-file-key"
}

/// Makes an encrypted backup.
pub fn seal(
    snapshot: &Snapshot,
    slots: &[SlotKey<'_>],
    created_ms: u64,
) -> Result<Vec<u8>, BackupError> {
    if slots.is_empty() || slots.len() > MAX_SLOTS {
        return Err(BackupError::Invalid(
            "a backup needs one to eight key slots",
        ));
    }
    let file_key = SecretKey::generate()?;
    let mut header = Vec::new();
    header.extend_from_slice(MAGIC);
    header.push(VERSION);
    header.push(slots.len() as u8);
    for slot in slots {
        let (kind, data) = match slot {
            SlotKey::Passphrase(p, params) => {
                let salt = random_array::<SALT_LEN>()?;
                let kek = passphrase::derive_key(p, &salt, params)?;
                (
                    SLOT_PASSPHRASE,
                    passphrase_slot(&kek, params, &salt, &file_key)?,
                )
            }
            SlotKey::Derived { key, params, salt } => (
                SLOT_PASSPHRASE,
                passphrase_slot(key, params, salt, &file_key)?,
            ),
            SlotKey::Key(k) => (SLOT_KEY, keys::wrap(k, wrap_purpose(), &file_key)?),
        };
        header.push(kind);
        header.extend_from_slice(&(data.len() as u16).to_be_bytes());
        header.extend_from_slice(&data);
    }
    let plain = container(snapshot, created_ms)?;
    let compressed =
        zstd::bulk::compress(&plain, 3).map_err(|_| BackupError::Invalid("compression"))?;
    let body = envelope::seal(&file_key, &body_context(&header), &compressed)?;
    Ok([header, body].concat())
}

fn passphrase_slot(
    kek: &SecretKey,
    params: &KdfParams,
    salt: &[u8; SALT_LEN],
    file_key: &SecretKey,
) -> Result<Vec<u8>, BackupError> {
    Ok([
        &params.to_bytes()[..],
        salt,
        &keys::wrap(kek, wrap_purpose(), file_key)?,
    ]
    .concat())
}

fn body_context(header: &[u8]) -> Vec<u8> {
    [b"fashionablyquick backup v1|".as_slice(), header].concat()
}

fn container(s: &Snapshot, created_ms: u64) -> Result<Vec<u8>, BackupError> {
    let manifest = Manifest {
        format: FORMAT.into(),
        version: VERSION,
        app_version: crate::VERSION.into(),
        created_ms,
        items: s.items.clone(),
        outfits: s.outfits.clone(),
        profile: s.profile.clone(),
        wear: s.wear.clone(),
        preferences: s.preferences.clone(),
        photos: s
            .photos
            .iter()
            .map(|p| ManifestPhoto {
                id: p.id.clone(),
                item_id: p.item_id.clone(),
                variant: p.variant.clone(),
                bytes: p.bytes.len() as u64,
                sha256: hex::encode(sha2::Sha256::digest(&p.bytes)),
            })
            .collect(),
    };
    let json = serde_json::to_vec(&manifest).map_err(|_| BackupError::Invalid("encoding"))?;
    let mut out =
        Vec::with_capacity(4 + json.len() + s.photos.iter().map(|p| p.bytes.len()).sum::<usize>());
    out.extend_from_slice(
        &(u32::try_from(json.len()).map_err(|_| BackupError::Invalid("manifest too large"))?)
            .to_be_bytes(),
    );
    out.extend_from_slice(&json);
    for p in &s.photos {
        out.extend_from_slice(&p.bytes);
    }
    Ok(out)
}

struct Parsed<'a> {
    header: &'a [u8],
    slots: Vec<(u8, &'a [u8])>,
    body: &'a [u8],
}

fn parse(bytes: &[u8]) -> Result<Parsed<'_>, BackupError> {
    if bytes.len() < 6 || &bytes[..4] != MAGIC {
        return Err(BackupError::Invalid("not a backup file"));
    }
    if bytes[4] > VERSION {
        return Err(BackupError::Newer(bytes[4]));
    }
    if bytes[4] != VERSION {
        return Err(BackupError::Invalid("unknown format version"));
    }
    let n = bytes[5] as usize;
    if n == 0 || n > MAX_SLOTS {
        return Err(BackupError::Invalid("slot count"));
    }
    let mut pos = 6;
    let mut slots = Vec::with_capacity(n);
    for _ in 0..n {
        if bytes.len() < pos + 3 {
            return Err(BackupError::Invalid("truncated header"));
        }
        let kind = bytes[pos];
        let len = u16::from_be_bytes([bytes[pos + 1], bytes[pos + 2]]) as usize;
        pos += 3;
        if bytes.len() < pos + len {
            return Err(BackupError::Invalid("truncated header"));
        }
        slots.push((kind, &bytes[pos..pos + len]));
        pos += len;
    }
    Ok(Parsed {
        header: &bytes[..pos],
        slots,
        body: &bytes[pos..],
    })
}

/// Lists a backup's key slots without opening it.
pub fn inspect(bytes: &[u8]) -> Result<Vec<SlotInfo>, BackupError> {
    let p = parse(bytes)?;
    let mut out = Vec::new();
    for (kind, data) in p.slots {
        match kind {
            SLOT_PASSPHRASE if data.len() > 28 => out.push(SlotInfo::Passphrase(
                KdfParams::from_bytes(data[..12].try_into().expect("12 bytes"))?,
            )),
            SLOT_KEY => out.push(SlotInfo::Key(envelope::header(data)?.key_id)),
            _ => {} // unknown slot types from newer versions are skipped
        }
    }
    Ok(out)
}

fn file_key(p: &Parsed<'_>, unlock: &Unlock<'_>) -> Result<SecretKey, BackupError> {
    for (kind, data) in &p.slots {
        match (kind, unlock) {
            (&SLOT_PASSPHRASE, Unlock::Passphrase(pw)) if data.len() > 28 => {
                let params = KdfParams::from_bytes(data[..12].try_into().expect("12 bytes"))?;
                let salt: [u8; SALT_LEN] = data[12..28].try_into().expect("16 bytes");
                let kek = passphrase::derive_key(pw, &salt, &params)?;
                match keys::unwrap(&kek, wrap_purpose(), &data[28..]) {
                    Ok(k) => return Ok(k),
                    Err(CryptoError::WrongKey | CryptoError::Tampered) => continue,
                    Err(e) => return Err(e.into()),
                }
            }
            (&SLOT_KEY, Unlock::Key(k)) => match keys::unwrap(k, wrap_purpose(), data) {
                Ok(fk) => return Ok(fk),
                Err(CryptoError::WrongKey) => continue,
                Err(e) => return Err(e.into()),
            },
            _ => {}
        }
    }
    Err(BackupError::NoMatchingSlot)
}

/// Opens and validates a backup.
pub fn open(bytes: &[u8], unlock: Unlock<'_>) -> Result<(Snapshot, u64), BackupError> {
    let p = parse(bytes)?;
    let key = file_key(&p, &unlock)?;
    let compressed = envelope::open(&key, &body_context(p.header), p.body)?;
    let plain = zstd::bulk::decompress(&compressed, MAX_PLAINTEXT)
        .map_err(|_| BackupError::Invalid("decompression"))?;
    read_container(&plain)
}

fn read_container(plain: &[u8]) -> Result<(Snapshot, u64), BackupError> {
    if plain.len() < 4 {
        return Err(BackupError::Invalid("truncated"));
    }
    let n = u32::from_be_bytes(plain[..4].try_into().expect("4 bytes")) as usize;
    if plain.len() < 4 + n {
        return Err(BackupError::Invalid("truncated manifest"));
    }
    let m: Manifest =
        serde_json::from_slice(&plain[4..4 + n]).map_err(|_| BackupError::Invalid("manifest"))?;
    if m.format != FORMAT {
        return Err(BackupError::Invalid("manifest format"));
    }
    if m.version > VERSION {
        return Err(BackupError::Newer(m.version));
    }
    let mut pos = 4 + n;
    let mut photos = Vec::with_capacity(m.photos.len());
    if m.photos.len() > MAX_PHOTOS {
        return Err(BackupError::Invalid("too many photos"));
    }
    for mp in &m.photos {
        let len = usize::try_from(mp.bytes).map_err(|_| BackupError::Invalid("photo size"))?;
        if plain.len() < pos + len {
            return Err(BackupError::Invalid("truncated photo"));
        }
        let bytes = plain[pos..pos + len].to_vec();
        pos += len;
        if hex::encode(sha2::Sha256::digest(&bytes)) != mp.sha256 {
            return Err(BackupError::Invalid("photo checksum"));
        }
        photos.push(SnapshotPhoto {
            id: mp.id.clone(),
            item_id: mp.item_id.clone(),
            variant: mp.variant.clone(),
            bytes,
        });
    }
    if pos != plain.len() {
        return Err(BackupError::Invalid("unexpected trailing data"));
    }
    let snapshot = Snapshot {
        items: m.items,
        outfits: m.outfits,
        profile: m.profile,
        wear: m.wear,
        preferences: m.preferences,
        photos,
    };
    validate(&snapshot)?;
    Ok((snapshot, m.created_ms))
}

/// Checks a snapshot from any source (backup or import) before it is restored: counts, record
/// validity, unique IDs, references and photo ownership.
pub fn validate(s: &Snapshot) -> Result<(), BackupError> {
    if s.items.len() > MAX_RECORDS || s.outfits.len() > MAX_RECORDS || s.wear.len() > MAX_RECORDS {
        return Err(BackupError::Invalid("too many records"));
    }
    let mut ids = std::collections::HashSet::new();
    for item in &s.items {
        item.clone().normalize_and_validate()?;
        if !ids.insert(item.id.as_str()) {
            return Err(BackupError::Invalid("duplicate item ID"));
        }
    }
    let mut seen = std::collections::HashSet::new();
    for o in &s.outfits {
        o.clone().normalize_and_validate()?;
        if !seen.insert(o.id.as_str()) {
            return Err(BackupError::Invalid("duplicate outfit ID"));
        }
        if !o.item_ids.iter().all(|id| ids.contains(id.as_str())) {
            return Err(BackupError::Invalid("an outfit references a missing item"));
        }
    }
    let mut seen = std::collections::HashSet::new();
    for w in &s.wear {
        w.validate()?;
        if !seen.insert(w.id.as_str()) {
            return Err(BackupError::Invalid("duplicate wear ID"));
        }
    }
    if let Some(p) = &s.profile {
        p.validate()?;
    }
    if let Some(p) = &s.preferences {
        p.validate()?;
    }
    let mut seen = std::collections::HashSet::new();
    for p in &s.photos {
        if uuid::Uuid::parse_str(&p.id).is_err() || !seen.insert(p.id.as_str()) {
            return Err(BackupError::Invalid("photo ID"));
        }
        if !ids.contains(p.item_id.as_str()) || !matches!(p.variant.as_str(), "original" | "cutout")
        {
            return Err(BackupError::Invalid("photo owner or variant"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> Snapshot {
        let mut item = Item::new("Shirt");
        item.category_id = Some("tops".into());
        let photo = SnapshotPhoto {
            id: crate::domain::new_id(),
            item_id: item.id.clone(),
            variant: "original".into(),
            bytes: [b"\x89PNG\r\n\x1a\n".to_vec(), vec![3u8; 2048]].concat(),
        };
        let outfit = Outfit {
            id: crate::domain::new_id(),
            name: "Office".into(),
            item_ids: vec![item.id.clone()],
            occasion: String::new(),
            notes: String::new(),
            missing_items: vec![],
        };
        Snapshot {
            items: vec![item],
            outfits: vec![outfit],
            photos: vec![photo],
            ..Default::default()
        }
    }

    fn cheap() -> KdfParams {
        KdfParams::testing()
    }

    #[test]
    fn opens_with_either_slot() {
        let s = snapshot();
        let backup_key = SecretKey::generate().unwrap();
        let b = seal(
            &s,
            &[
                SlotKey::Passphrase("recovery words here", cheap()),
                SlotKey::Key(&backup_key),
            ],
            42,
        )
        .unwrap();
        assert_eq!(
            open(&b, Unlock::Passphrase("recovery words here")).unwrap(),
            (s.clone(), 42)
        );
        assert_eq!(open(&b, Unlock::Key(&backup_key)).unwrap().0, s);
        let info = inspect(&b).unwrap();
        assert_eq!(
            info,
            vec![
                SlotInfo::Passphrase(cheap()),
                SlotInfo::Key(backup_key.key_id())
            ]
        );
    }

    #[test]
    fn wrong_passphrase_or_key_is_refused() {
        let b = seal(&snapshot(), &[SlotKey::Passphrase("right", cheap())], 0).unwrap();
        assert_eq!(
            open(&b, Unlock::Passphrase("wrong")),
            Err(BackupError::NoMatchingSlot)
        );
        assert_eq!(
            open(&b, Unlock::Key(&SecretKey::generate().unwrap())),
            Err(BackupError::NoMatchingSlot)
        );
    }

    #[test]
    fn a_prederived_key_makes_the_same_kind_of_slot() {
        let salt = [9u8; SALT_LEN];
        let kek = passphrase::derive_key("pw", &salt, &cheap()).unwrap();
        let b = seal(
            &snapshot(),
            &[SlotKey::Derived {
                key: &kek,
                params: cheap(),
                salt,
            }],
            0,
        )
        .unwrap();
        assert!(open(&b, Unlock::Passphrase("pw")).is_ok());
    }

    #[test]
    fn any_change_to_the_file_is_detected() {
        let key = SecretKey::generate().unwrap();
        let b = seal(
            &snapshot(),
            &[SlotKey::Key(&key), SlotKey::Passphrase("pw", cheap())],
            0,
        )
        .unwrap();
        for i in (0..b.len()).step_by(7) {
            let mut t = b.clone();
            t[i] ^= 0x01;
            assert!(open(&t, Unlock::Key(&key)).is_err(), "byte {i} accepted");
        }
        for n in [0, 5, 10, b.len() / 2, b.len() - 1] {
            assert!(
                open(&b[..n], Unlock::Key(&key)).is_err(),
                "length {n} accepted"
            );
        }
    }

    #[test]
    fn removing_a_slot_breaks_the_file() {
        // The header (with all slots) is authenticated, so a slot can't be stripped.
        let key = SecretKey::generate().unwrap();
        let b = seal(
            &snapshot(),
            &[SlotKey::Key(&key), SlotKey::Passphrase("pw", cheap())],
            0,
        )
        .unwrap();
        let p = parse(&b).unwrap();
        let first_slot_len = 3 + p.slots[0].1.len();
        let mut stripped = b[..5].to_vec();
        stripped.push(1);
        stripped.extend_from_slice(&b[6 + first_slot_len..]);
        assert!(open(&stripped, Unlock::Passphrase("pw")).is_err());
    }

    #[test]
    fn newer_formats_are_reported() {
        let key = SecretKey::generate().unwrap();
        let mut b = seal(&snapshot(), &[SlotKey::Key(&key)], 0).unwrap();
        b[4] = 2;
        assert_eq!(open(&b, Unlock::Key(&key)), Err(BackupError::Newer(2)));
    }

    #[test]
    fn invalid_contents_are_refused() {
        let mut s = snapshot();
        s.outfits[0].item_ids = vec![crate::domain::new_id()];
        assert_eq!(
            validate(&s),
            Err(BackupError::Invalid("an outfit references a missing item"))
        );
        let mut s = snapshot();
        s.items.push(s.items[0].clone());
        assert!(validate(&s).is_err());
        let mut s = snapshot();
        s.photos[0].item_id = crate::domain::new_id();
        assert!(validate(&s).is_err());
    }

    #[test]
    fn needs_at_least_one_slot() {
        assert!(seal(&snapshot(), &[], 0).is_err());
    }
}
