//! Where the master key lives.
//!
//! On desktop the master key is a random 256-bit key in the OS keystore: the macOS Keychain, the
//! Windows Credential Manager, or the Linux Secret Service (GNOME Keyring, KWallet). Android and
//! iOS implement [`KeyStore`] in their own app layers (Android Keystore, iOS Keychain) and pass it
//! in. The approach follows OpenPacketLab's `opl-vault`.
//!
//! When no keystore is reachable, the app must not silently fall back to an unprotected key; it
//! asks the person to set a passphrase instead (see [`crate::crypto::passphrase`]).

use crate::crypto::{CryptoError, SecretKey};
use subtle::ConstantTimeEq;

/// Keystore service name: the app ID.
pub const SERVICE: &str = crate::APP_ID;
/// Keystore account name for the master key.
pub const ACCOUNT: &str = "master-key-v1";

/// Problems reaching the keystore.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyStoreError {
    /// The keystore exists but couldn't be used right now (locked, no session bus, denied).
    #[error("the system keystore can't be reached: {0}")]
    Unavailable(String),
    /// The entry exists but isn't a 256-bit key.
    #[error("the keystore entry isn't a FashionablyQuick key")]
    Corrupt,
    /// The keystore didn't keep the key it was given.
    #[error("the system keystore didn't keep the key")]
    NotKept,
    /// Making a key failed.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
}

/// A place to keep the master key.
pub trait KeyStore: Send + Sync {
    /// `Ok(None)` when there's no key yet.
    fn load(&self) -> Result<Option<SecretKey>, KeyStoreError>;
    /// Saves the key, replacing any previous one.
    fn store(&self, key: &SecretKey) -> Result<(), KeyStoreError>;
    /// Removes the key. Data encrypted under it becomes unreadable unless a recovery kit exists.
    fn delete(&self) -> Result<(), KeyStoreError>;
}

/// Gets the master key, creating one the first time. A new key is used only after reading it
/// back from the keystore, so a keystore that silently drops writes can't strand data.
pub fn master_key(store: &dyn KeyStore) -> Result<SecretKey, KeyStoreError> {
    if let Some(k) = store.load()? {
        return Ok(k);
    }
    let k = SecretKey::generate()?;
    store.store(&k)?;
    match store.load()? {
        Some(back) if bool::from(back.as_bytes().ct_eq(k.as_bytes())) => Ok(k),
        _ => Err(KeyStoreError::NotKept),
    }
}

/// The operating system's keystore.
#[cfg(feature = "os-keystore")]
pub struct OsKeyStore {
    service: String,
    account: String,
}

#[cfg(feature = "os-keystore")]
impl OsKeyStore {
    /// The app's master key entry.
    pub fn new() -> Self {
        Self::with_names(SERVICE, ACCOUNT)
    }

    /// Another entry (separate profiles, tests).
    pub fn with_names(service: &str, account: &str) -> Self {
        Self {
            service: service.into(),
            account: account.into(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, KeyStoreError> {
        keyring::Entry::new(&self.service, &self.account)
            .map_err(|e| KeyStoreError::Unavailable(e.to_string()))
    }
}

#[cfg(feature = "os-keystore")]
impl Default for OsKeyStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "os-keystore")]
impl KeyStore for OsKeyStore {
    fn load(&self) -> Result<Option<SecretKey>, KeyStoreError> {
        match self.entry()?.get_secret() {
            Ok(raw) => {
                let raw = zeroize::Zeroizing::new(raw);
                let b: [u8; 32] = raw
                    .as_slice()
                    .try_into()
                    .map_err(|_| KeyStoreError::Corrupt)?;
                Ok(Some(SecretKey::from_bytes(b)))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(KeyStoreError::Unavailable(e.to_string())),
        }
    }

    fn store(&self, key: &SecretKey) -> Result<(), KeyStoreError> {
        self.entry()?
            .set_secret(key.as_bytes())
            .map_err(|e| KeyStoreError::Unavailable(e.to_string()))
    }

    fn delete(&self) -> Result<(), KeyStoreError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(KeyStoreError::Unavailable(e.to_string())),
        }
    }
}

/// An in-memory keystore, for tests and for the browser build (which keeps its key wrapped by a
/// passphrase instead).
#[derive(Default)]
pub struct MemoryKeyStore {
    key: std::sync::Mutex<Option<SecretKey>>,
    /// Pretend the keystore can't be reached.
    pub unavailable: bool,
    /// Pretend the keystore accepts writes but forgets them.
    pub forgetful: bool,
}

impl KeyStore for MemoryKeyStore {
    fn load(&self) -> Result<Option<SecretKey>, KeyStoreError> {
        if self.unavailable {
            return Err(KeyStoreError::Unavailable("test".into()));
        }
        Ok(self.key.lock().expect("lock").clone())
    }

    fn store(&self, key: &SecretKey) -> Result<(), KeyStoreError> {
        if self.unavailable {
            return Err(KeyStoreError::Unavailable("test".into()));
        }
        if !self.forgetful {
            *self.key.lock().expect("lock") = Some(key.clone());
        }
        Ok(())
    }

    fn delete(&self) -> Result<(), KeyStoreError> {
        *self.key.lock().expect("lock") = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_once_then_reuses() {
        let s = MemoryKeyStore::default();
        let a = master_key(&s).unwrap();
        let b = master_key(&s).unwrap();
        assert_eq!(a, b);
        s.delete().unwrap();
        assert_ne!(master_key(&s).unwrap(), a);
    }

    #[test]
    fn unreachable_keystore_is_an_error_not_a_fallback() {
        let s = MemoryKeyStore {
            unavailable: true,
            ..Default::default()
        };
        assert!(matches!(master_key(&s), Err(KeyStoreError::Unavailable(_))));
    }

    #[test]
    fn a_keystore_that_drops_writes_is_detected() {
        let s = MemoryKeyStore {
            forgetful: true,
            ..Default::default()
        };
        assert_eq!(master_key(&s), Err(KeyStoreError::NotKept));
    }

    /// Uses the real OS keystore. Run by hand on a desktop session: `cargo test -- --ignored`.
    #[cfg(feature = "os-keystore")]
    #[test]
    #[ignore = "needs an unlocked desktop keystore"]
    fn os_keystore_round_trip() {
        let s = OsKeyStore::with_names(SERVICE, "test-only-key");
        let k = master_key(&s).unwrap();
        assert_eq!(s.load().unwrap(), Some(k));
        s.delete().unwrap();
        assert_eq!(s.load().unwrap(), None);
    }
}
