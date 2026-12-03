//! The key hierarchy.
//!
//! ```text
//! master key (OS keystore, or unwrapped from a passphrase-protected recovery kit)
//!   └─ wraps ─ data key per collection (stored wrapped in the database)
//!        ├─ HKDF ─ record subkey per (kind, ID)  ─ encrypts that record
//!        └─ wraps ─ random file key per photo     ─ encrypts that photo
//! ```
//!
//! A data key can also be wrapped for a friend's device with
//! [`identity::seal_to`](super::identity::seal_to); that is how read-only shares work.

use super::{CryptoError, SecretKey, envelope};

const WRAP_CONTEXT: &[u8] = b"fashionablyquick key wrap v1|";

/// Wraps `key` under `wrapping` for one `purpose` (for example `"collection/<uuid>"`). The
/// result is an envelope naming the wrapping key.
pub fn wrap(wrapping: &SecretKey, purpose: &str, key: &SecretKey) -> Result<Vec<u8>, CryptoError> {
    envelope::seal(
        wrapping,
        &[WRAP_CONTEXT, purpose.as_bytes()].concat(),
        key.as_bytes(),
    )
}

/// Unwraps a key made by [`wrap`] with the same wrapping key and purpose.
pub fn unwrap(
    wrapping: &SecretKey,
    purpose: &str,
    wrapped: &[u8],
) -> Result<SecretKey, CryptoError> {
    let raw = zeroize::Zeroizing::new(envelope::open(
        wrapping,
        &[WRAP_CONTEXT, purpose.as_bytes()].concat(),
        wrapped,
    )?);
    let bytes: [u8; 32] = raw
        .as_slice()
        .try_into()
        .map_err(|_| CryptoError::Tampered)?;
    Ok(SecretKey::from_bytes(bytes))
}

fn record_context(kind: &str, id: &str) -> Vec<u8> {
    format!("fashionablyquick record v1|{kind}|{id}").into_bytes()
}

/// Encrypts one record. The record's kind and ID are bound into both its subkey and the
/// envelope's associated data, so a ciphertext can't be moved to another record unnoticed. The
/// header names the data key (not the subkey), so readers know which key to fetch.
pub fn seal_record(
    data_key: &SecretKey,
    kind: &str,
    id: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let ctx = record_context(kind, id);
    let nonce = super::random_array::<24>()?;
    envelope::seal_parts(
        &data_key.derive(&ctx),
        data_key.key_id(),
        &nonce,
        &ctx,
        plaintext,
    )
}

/// Decrypts a record made by [`seal_record`].
pub fn open_record(
    data_key: &SecretKey,
    kind: &str,
    id: &str,
    sealed: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let ctx = record_context(kind, id);
    envelope::open_parts(&data_key.derive(&ctx), data_key.key_id(), &ctx, sealed)
}

/// Magic for an encrypted photo file.
pub const PHOTO_MAGIC: &[u8; 4] = b"FQP1";

/// Encrypts a photo under a fresh random file key, wrapped by the data key.
///
/// ```text
/// "FQP1" | u16 BE length of wrapped key | wrapped file key (envelope) | photo (envelope)
/// ```
///
/// A per-photo key means a single photo can later be shared by re-wrapping 32 bytes instead of
/// re-encrypting the image.
pub fn seal_photo(
    data_key: &SecretKey,
    photo_id: &str,
    bytes: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let file_key = SecretKey::generate()?;
    let wrapped = wrap(data_key, &format!("photo/{photo_id}"), &file_key)?;
    let body = envelope::seal(
        &file_key,
        format!("fashionablyquick photo v1|{photo_id}").as_bytes(),
        bytes,
    )?;
    let len = u16::try_from(wrapped.len()).expect("a wrapped key is under 100 bytes");
    let mut out = Vec::with_capacity(6 + wrapped.len() + body.len());
    out.extend_from_slice(PHOTO_MAGIC);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&wrapped);
    out.extend_from_slice(&body);
    Ok(out)
}

/// Splits an encrypted photo into its wrapped key and body.
fn photo_parts(sealed: &[u8]) -> Result<(&[u8], &[u8]), CryptoError> {
    if sealed.len() < 6 || &sealed[..4] != PHOTO_MAGIC {
        return Err(CryptoError::Malformed(
            "not an encrypted FashionablyQuick photo",
        ));
    }
    let len = u16::from_be_bytes([sealed[4], sealed[5]]) as usize;
    if sealed.len() < 6 + len {
        return Err(CryptoError::Malformed("truncated photo"));
    }
    Ok((&sealed[6..6 + len], &sealed[6 + len..]))
}

/// The file key of an encrypted photo, for sharing that one photo.
pub fn photo_key(
    data_key: &SecretKey,
    photo_id: &str,
    sealed: &[u8],
) -> Result<SecretKey, CryptoError> {
    let (wrapped, _) = photo_parts(sealed)?;
    unwrap(data_key, &format!("photo/{photo_id}"), wrapped)
}

/// Decrypts a photo made by [`seal_photo`].
pub fn open_photo(
    data_key: &SecretKey,
    photo_id: &str,
    sealed: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let file_key = photo_key(data_key, photo_id, sealed)?;
    let (_, body) = photo_parts(sealed)?;
    envelope::open(
        &file_key,
        format!("fashionablyquick photo v1|{photo_id}").as_bytes(),
        body,
    )
}

/// Every generation of a collection's data key. New data is sealed with the current key; old
/// data stays readable through the key ID in each envelope header. A key is rotated when a
/// device is removed, so it can't read anything written afterwards.
#[derive(Clone, Default)]
pub struct KeyRing {
    keys: Vec<(u32, SecretKey)>,
}

impl std::fmt::Debug for KeyRing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<String> = self
            .keys
            .iter()
            .map(|(e, k)| format!("{e}:{}", k.key_id()))
            .collect();
        write!(f, "KeyRing({})", ids.join(", "))
    }
}

impl KeyRing {
    /// A ring with one key at epoch 0.
    pub fn new(first: SecretKey) -> Self {
        Self {
            keys: vec![(0, first)],
        }
    }

    /// Adds a key (ignored if already present). Returns true if it was new.
    pub fn add(&mut self, epoch: u32, key: SecretKey) -> bool {
        if self.keys.iter().any(|(_, k)| k.key_id() == key.key_id()) {
            return false;
        }
        self.keys.push((epoch, key));
        true
    }

    /// The key new data is sealed with: highest epoch, ties broken by key ID, so devices that
    /// rotated at the same time all settle on the same key.
    pub fn current(&self) -> &SecretKey {
        &self
            .keys
            .iter()
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.key_id().cmp(&b.1.key_id())))
            .expect("a key ring is never empty")
            .1
    }

    /// The current epoch.
    pub fn epoch(&self) -> u32 {
        self.keys.iter().map(|(e, _)| *e).max().unwrap_or(0)
    }

    /// Every key with its epoch.
    pub fn all(&self) -> impl Iterator<Item = (u32, &SecretKey)> {
        self.keys.iter().map(|(e, k)| (*e, k))
    }

    /// The key with this ID.
    pub fn get(&self, id: super::KeyId) -> Option<&SecretKey> {
        self.keys
            .iter()
            .find(|(_, k)| k.key_id() == id)
            .map(|(_, k)| k)
    }

    /// The key an envelope (or a record sealed with [`seal_record`]) names in its header.
    pub fn for_envelope(&self, data: &[u8]) -> Result<&SecretKey, CryptoError> {
        self.get(envelope::header(data)?.key_id)
            .ok_or(CryptoError::WrongKey)
    }

    /// Seals a record with the current key.
    pub fn seal_record(
        &self,
        kind: &str,
        id: &str,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        seal_record(self.current(), kind, id, plaintext)
    }

    /// Opens a record sealed with any key in the ring.
    pub fn open_record(&self, kind: &str, id: &str, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        open_record(self.for_envelope(sealed)?, kind, id, sealed)
    }

    /// Seals a photo with the current key.
    pub fn seal_photo(&self, photo_id: &str, bytes: &[u8]) -> Result<Vec<u8>, CryptoError> {
        seal_photo(self.current(), photo_id, bytes)
    }

    /// Opens a photo whose file key was wrapped by any key in the ring.
    pub fn open_photo(&self, photo_id: &str, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (wrapped, _) = photo_parts(sealed)?;
        open_photo(self.for_envelope(wrapped)?, photo_id, sealed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_ring_reads_old_generations_and_writes_with_the_newest() {
        let old = SecretKey::generate().unwrap();
        let mut ring = KeyRing::new(old.clone());
        let before = ring.seal_record("item", "1", b"old").unwrap();
        let photo = ring.seal_photo("p", b"img").unwrap();
        let new = SecretKey::generate().unwrap();
        assert!(ring.add(1, new.clone()));
        assert!(!ring.add(1, new.clone()), "adding twice is a no-op");
        assert_eq!(ring.current(), &new);
        assert_eq!(ring.open_record("item", "1", &before).unwrap(), b"old");
        assert_eq!(ring.open_photo("p", &photo).unwrap(), b"img");
        let after = ring.seal_record("item", "1", b"new").unwrap();
        assert_eq!(envelope::header(&after).unwrap().key_id, new.key_id());
        // A device holding only the old key can't read new data.
        assert_eq!(
            open_record(&old, "item", "1", &after),
            Err(CryptoError::WrongKey)
        );
        assert_eq!(
            KeyRing::new(old).open_record("item", "1", &after),
            Err(CryptoError::WrongKey)
        );
    }

    #[test]
    fn concurrent_rotations_settle_on_the_same_key() {
        let base = SecretKey::generate().unwrap();
        let (x, y) = (
            SecretKey::generate().unwrap(),
            SecretKey::generate().unwrap(),
        );
        let mut a = KeyRing::new(base.clone());
        a.add(1, x.clone());
        a.add(1, y.clone());
        let mut b = KeyRing::new(base);
        b.add(1, y);
        b.add(1, x);
        assert_eq!(a.current(), b.current());
    }

    #[test]
    fn wrap_round_trip_and_purpose_binding() {
        let master = SecretKey::generate().unwrap();
        let dk = SecretKey::generate().unwrap();
        let w = wrap(&master, "collection/a", &dk).unwrap();
        assert_eq!(unwrap(&master, "collection/a", &w).unwrap(), dk);
        assert_eq!(
            unwrap(&master, "collection/b", &w),
            Err(CryptoError::Tampered)
        );
        let other = SecretKey::generate().unwrap();
        assert_eq!(
            unwrap(&other, "collection/a", &w),
            Err(CryptoError::WrongKey)
        );
    }

    #[test]
    fn records_are_bound_to_kind_and_id() {
        let dk = SecretKey::generate().unwrap();
        let s = seal_record(&dk, "item", "1", b"{\"name\":\"Shirt\"}").unwrap();
        assert_eq!(envelope::header(&s).unwrap().key_id, dk.key_id());
        assert_eq!(
            open_record(&dk, "item", "1", &s).unwrap(),
            b"{\"name\":\"Shirt\"}"
        );
        assert_eq!(
            open_record(&dk, "item", "2", &s),
            Err(CryptoError::Tampered)
        );
        assert_eq!(
            open_record(&dk, "outfit", "1", &s),
            Err(CryptoError::Tampered)
        );
        // A record ciphertext can't be opened as a plain envelope with the data key either.
        assert!(envelope::open(&dk, b"fashionablyquick record v1|item|1", &s).is_err());
    }

    #[test]
    fn record_tamper_is_rejected() {
        let dk = SecretKey::generate().unwrap();
        let s = seal_record(&dk, "item", "1", b"data").unwrap();
        for i in 0..s.len() {
            let mut t = s.clone();
            t[i] ^= 0x01;
            assert!(open_record(&dk, "item", "1", &t).is_err(), "byte {i}");
        }
    }

    #[test]
    fn photos_round_trip_with_their_own_key() {
        let dk = SecretKey::generate().unwrap();
        let img = vec![0x89u8; 5000];
        let s = seal_photo(&dk, "p1", &img).unwrap();
        assert_eq!(open_photo(&dk, "p1", &s).unwrap(), img);
        assert!(open_photo(&dk, "p2", &s).is_err());
        let k1 = photo_key(&dk, "p1", &s).unwrap();
        let s2 = seal_photo(&dk, "p1", &img).unwrap();
        assert_ne!(
            k1,
            photo_key(&dk, "p1", &s2).unwrap(),
            "each photo gets a fresh key"
        );
        assert!(open_photo(&SecretKey::generate().unwrap(), "p1", &s).is_err());
    }

    #[test]
    fn photo_tamper_and_truncation_are_rejected() {
        let dk = SecretKey::generate().unwrap();
        let s = seal_photo(&dk, "p", b"pixels").unwrap();
        for i in 0..s.len() {
            let mut t = s.clone();
            t[i] ^= 0x80;
            assert!(open_photo(&dk, "p", &t).is_err(), "byte {i}");
        }
        for n in 0..s.len() {
            assert!(open_photo(&dk, "p", &s[..n]).is_err(), "length {n}");
        }
    }
}
