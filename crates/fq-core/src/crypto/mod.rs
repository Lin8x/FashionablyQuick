//! Encryption for everything FashionablyQuick stores or sends.
//!
//! All primitives come from RustCrypto and dalek crates; this module only combines them. The
//! algorithms, key hierarchy and byte formats are documented in `docs/encryption.md`.
//!
//! - [`envelope`]: XChaCha20-Poly1305 with a versioned header (format version, algorithm, key ID).
//! - [`keys`]: the master key, data keys wrapped by it, per-record subkeys and per-photo keys.
//! - [`passphrase`]: Argon2id key derivation and a passphrase strength meter.
//! - [`identity`]: device keys: X-Wing (X25519 + ML-KEM-768) for key exchange, Ed25519 + ML-DSA-65
//!   for signatures.

pub mod envelope;
pub mod identity;
pub mod keys;
pub mod passphrase;

use zeroize::{Zeroize, ZeroizeOnDrop};

/// What can go wrong when opening encrypted data. Messages are plain words for logs; the apps
/// show their own translated text per variant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    /// The data names a different key than the one given.
    #[error("this was encrypted with a different key")]
    WrongKey,
    /// Authentication failed: the data, its header or its context were changed, or the key or
    /// passphrase is wrong.
    #[error("the data was changed, damaged, or the key or passphrase is wrong")]
    Tampered,
    /// A newer format or an algorithm this build doesn't know.
    #[error("unsupported format version {version} or algorithm {algorithm}")]
    Unsupported {
        /// Format version found in the header.
        version: u8,
        /// Algorithm ID found in the header.
        algorithm: u8,
    },
    /// Not data in this format at all, or truncated.
    #[error("malformed encrypted data: {0}")]
    Malformed(&'static str),
    /// Key derivation parameters outside what this build accepts.
    #[error("unacceptable key derivation parameters: {0}")]
    Parameters(&'static str),
    /// A signature didn't verify.
    #[error("the signature is not valid")]
    BadSignature,
    /// The operating system's random number generator failed.
    #[error("the system random number generator failed")]
    Random,
}

/// Fills `out` with random bytes from the operating system.
pub fn fill_random(out: &mut [u8]) -> Result<(), CryptoError> {
    getrandom::fill(out).map_err(|_| CryptoError::Random)
}

/// `N` random bytes from the operating system.
pub fn random_array<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut b = [0u8; N];
    fill_random(&mut b)?;
    Ok(b)
}

/// A cryptographically secure RNG backed by the operating system, for crates that want one.
pub(crate) fn os_rng() -> rand_core::UnwrapErr<getrandom::SysRng> {
    rand_core::UnwrapErr(getrandom::SysRng)
}

/// A 256-bit secret key, wiped from memory when dropped. Never printed.
#[derive(Clone, Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
pub struct SecretKey([u8; 32]);

impl SecretKey {
    /// A new random key.
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(Self(random_array()?))
    }

    /// Wraps existing key bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The raw key. Keep the result short-lived.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// A short, non-secret name for this key (8 bytes of HKDF-SHA256 output), stored in headers
    /// so the right key can be found and a wrong key reported clearly.
    pub fn key_id(&self) -> KeyId {
        let mut out = [0u8; 8];
        hkdf_expand(&self.0, b"fashionablyquick key id v1", &mut out);
        KeyId(out)
    }

    /// A subkey for one purpose, derived with HKDF-SHA256. Different `info` gives unrelated keys.
    pub fn derive(&self, info: &[u8]) -> SecretKey {
        let mut out = [0u8; 32];
        hkdf_expand(&self.0, info, &mut out);
        SecretKey(out)
    }
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SecretKey({})", self.key_id())
    }
}

/// HKDF-SHA256 expand from a uniformly random key (extract with no salt).
pub(crate) fn hkdf_expand(ikm: &[u8], info: &[u8], out: &mut [u8]) {
    hkdf::Hkdf::<sha2::Sha256>::new(None, ikm)
        .expand(info, out)
        .expect("output length is far below HKDF-SHA256's limit");
}

/// The non-secret identifier of a key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyId(pub [u8; 8]);

impl std::fmt::Display for KeyId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&hex::encode(self.0))
    }
}

impl std::fmt::Debug for KeyId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeyId({self})")
    }
}

impl std::str::FromStr for KeyId {
    type Err = CryptoError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut b = [0u8; 8];
        hex::decode_to_slice(s, &mut b).map_err(|_| CryptoError::Malformed("key ID"))?;
        Ok(KeyId(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_random_and_ids_differ() {
        let a = SecretKey::generate().unwrap();
        let b = SecretKey::generate().unwrap();
        assert_ne!(a, b);
        assert_ne!(a.key_id(), b.key_id());
        assert_eq!(a.key_id(), a.clone().key_id());
    }

    #[test]
    fn debug_never_prints_key_bytes() {
        let k = SecretKey::from_bytes([0xab; 32]);
        let s = format!("{k:?}");
        assert!(!s.contains("abab"), "{s}");
        assert!(s.starts_with("SecretKey("));
    }

    #[test]
    fn derived_keys_are_separated_by_info() {
        let k = SecretKey::from_bytes([7; 32]);
        assert_ne!(k.derive(b"a"), k.derive(b"b"));
        assert_eq!(k.derive(b"a"), k.derive(b"a"));
        assert_ne!(k.derive(b"a"), k);
    }

    #[test]
    fn key_id_round_trips_as_hex() {
        let id = SecretKey::from_bytes([1; 32]).key_id();
        assert_eq!(id.to_string().parse::<KeyId>().unwrap(), id);
        assert!("zz".parse::<KeyId>().is_err());
    }
}
