//! Authenticated encryption with a versioned header.
//!
//! ```text
//! offset  size  field
//! 0       3     magic "FQE"
//! 3       1     format version (1)
//! 4       1     algorithm (1 = XChaCha20-Poly1305)
//! 5       8     key ID of the key that encrypted it
//! 13      24    random nonce
//! 37      n+16  ciphertext and Poly1305 tag
//! ```
//!
//! The associated data is the 37-byte header followed by a caller-chosen context string (for
//! example `item/<uuid>`). Changing any header byte, moving the data to another context, or
//! using another key all make [`open`] fail. XChaCha20's 192-bit nonces are safe to pick at
//! random for any realistic number of messages under one key.

use super::{CryptoError, KeyId, SecretKey, random_array};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use subtle::ConstantTimeEq;

/// The first bytes of every envelope.
pub const MAGIC: &[u8; 3] = b"FQE";
/// The envelope format version this build writes.
pub const VERSION: u8 = 1;
/// Algorithm ID for XChaCha20-Poly1305.
pub const ALG_XCHACHA20_POLY1305: u8 = 1;
/// Header length in bytes.
pub const HEADER_LEN: usize = 3 + 1 + 1 + 8 + 24;
/// Bytes an envelope adds to the plaintext.
pub const OVERHEAD: usize = HEADER_LEN + 16;

/// Encrypts `plaintext` under `key`, bound to `context`.
pub fn seal(key: &SecretKey, context: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    seal_with_nonce(key, &random_array::<24>()?, context, plaintext)
}

/// [`seal`] with a given nonce. Only for known-answer tests: a nonce must never repeat under a key.
#[doc(hidden)]
pub fn seal_with_nonce(
    key: &SecretKey,
    nonce: &[u8; 24],
    context: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    seal_parts(key, key.key_id(), nonce, context, plaintext)
}

/// Encrypts with `enc` while naming `key_id` in the header. Used where the encryption key is
/// derived from the named key (record subkeys).
pub(crate) fn seal_parts(
    enc: &SecretKey,
    key_id: KeyId,
    nonce: &[u8; 24],
    context: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut out = Vec::with_capacity(OVERHEAD + plaintext.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.push(ALG_XCHACHA20_POLY1305);
    out.extend_from_slice(&key_id.0);
    out.extend_from_slice(nonce);
    let aad = [&out[..], context].concat();
    let ct = aead_encrypt(enc, nonce, &aad, plaintext)?;
    out.extend_from_slice(&ct);
    Ok(out)
}

/// XChaCha20-Poly1305 encryption: ciphertext followed by the 16-byte tag. Every envelope goes
/// through this one call; it is public so known-answer tests can check it directly.
#[doc(hidden)]
pub fn aead_encrypt(
    key: &SecretKey,
    nonce: &[u8; 24],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    XChaCha20Poly1305::new(key.as_bytes().into())
        .encrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Malformed("plaintext too long"))
}

/// The inverse of [`aead_encrypt`].
#[doc(hidden)]
pub fn aead_decrypt(
    key: &SecretKey,
    nonce: &[u8; 24],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    XChaCha20Poly1305::new(key.as_bytes().into())
        .decrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Tampered)
}

/// Decrypts with `enc` after checking the header names `key_id`.
pub(crate) fn open_parts(
    enc: &SecretKey,
    key_id: KeyId,
    context: &[u8],
    data: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let h = header(data)?;
    if !bool::from(h.key_id.0.ct_eq(&key_id.0)) {
        return Err(CryptoError::WrongKey);
    }
    let mut nonce = [0u8; 24];
    nonce.copy_from_slice(&data[13..HEADER_LEN]);
    let aad = [&data[..HEADER_LEN], context].concat();
    aead_decrypt(enc, &nonce, &aad, &data[HEADER_LEN..])
}

/// The parsed header of an envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Format version.
    pub version: u8,
    /// Algorithm ID.
    pub algorithm: u8,
    /// The key that encrypted it.
    pub key_id: KeyId,
}

/// Reads the header without decrypting, to find which key is needed.
pub fn header(data: &[u8]) -> Result<Header, CryptoError> {
    if data.len() < 5 || &data[..3] != MAGIC {
        return Err(CryptoError::Malformed(
            "not an encrypted FashionablyQuick envelope",
        ));
    }
    let (version, algorithm) = (data[3], data[4]);
    if version != VERSION || algorithm != ALG_XCHACHA20_POLY1305 {
        return Err(CryptoError::Unsupported { version, algorithm });
    }
    if data.len() < OVERHEAD {
        return Err(CryptoError::Malformed("truncated"));
    }
    let mut id = [0u8; 8];
    id.copy_from_slice(&data[5..13]);
    Ok(Header {
        version,
        algorithm,
        key_id: KeyId(id),
    })
}

/// Decrypts an envelope made by [`seal`] with the same key and context.
pub fn open(key: &SecretKey, context: &[u8], data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    open_parts(key, key.key_id(), context, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> SecretKey {
        SecretKey::from_bytes([42; 32])
    }

    #[test]
    fn round_trip() {
        let k = key();
        let sealed = seal(&k, b"item/1", b"a blue shirt").unwrap();
        assert_eq!(sealed.len(), OVERHEAD + 12);
        assert_eq!(open(&k, b"item/1", &sealed).unwrap(), b"a blue shirt");
        assert_eq!(header(&sealed).unwrap().key_id, k.key_id());
    }

    #[test]
    fn empty_plaintext() {
        let k = key();
        let sealed = seal(&k, b"", b"").unwrap();
        assert_eq!(open(&k, b"", &sealed).unwrap(), b"");
    }

    #[test]
    fn nonces_differ_each_time() {
        let k = key();
        assert_ne!(
            seal(&k, b"c", b"same").unwrap(),
            seal(&k, b"c", b"same").unwrap()
        );
    }

    #[test]
    fn every_flipped_bit_is_rejected() {
        let k = key();
        let sealed = seal(&k, b"ctx", b"secret closet").unwrap();
        for i in 0..sealed.len() {
            for bit in 0..8 {
                let mut t = sealed.clone();
                t[i] ^= 1 << bit;
                assert!(open(&k, b"ctx", &t).is_err(), "byte {i} bit {bit} accepted");
            }
        }
    }

    #[test]
    fn truncation_is_rejected() {
        let k = key();
        let sealed = seal(&k, b"ctx", b"secret").unwrap();
        for n in 0..sealed.len() {
            assert!(
                open(&k, b"ctx", &sealed[..n]).is_err(),
                "length {n} accepted"
            );
        }
    }

    #[test]
    fn wrong_context_is_rejected() {
        let k = key();
        let sealed = seal(&k, b"item/1", b"x").unwrap();
        assert_eq!(open(&k, b"item/2", &sealed), Err(CryptoError::Tampered));
    }

    #[test]
    fn wrong_key_is_named() {
        let sealed = seal(&key(), b"c", b"x").unwrap();
        let other = SecretKey::from_bytes([1; 32]);
        assert_eq!(open(&other, b"c", &sealed), Err(CryptoError::WrongKey));
    }

    #[test]
    fn newer_versions_are_reported() {
        let k = key();
        let mut sealed = seal(&k, b"c", b"x").unwrap();
        sealed[3] = 2;
        assert_eq!(
            open(&k, b"c", &sealed),
            Err(CryptoError::Unsupported {
                version: 2,
                algorithm: 1
            })
        );
        assert!(matches!(header(b"nope"), Err(CryptoError::Malformed(_))));
    }
}
