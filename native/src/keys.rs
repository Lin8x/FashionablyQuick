//! Where the native apps keep the closet's master key.
//!
//! - Without a passphrase lock: in the OS keystore (macOS Keychain, Windows Credential Manager,
//!   Linux Secret Service), as a raw 256-bit key, read back after writing so a keystore that
//!   drops writes can't strand the closet.
//! - With a passphrase lock: sealed with the passphrase (FQW1, Argon2id ≥ 256 MiB) in
//!   `<app data>/master-key.fqw`, readable only by this user, and removed from the keystore.
//!
//! If no keystore can be reached, the app asks for a passphrase instead of keeping an
//! unprotected key (see fq_core::keystore).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

/// The passphrase-sealed key file in the app data folder.
pub const SEALED: &str = "master-key.fqw";

/// What `key_load` found.
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Stored {
    /// The raw key from the OS keystore.
    Keystore {
        /// Base64 of the 32-byte key.
        key: String,
    },
    /// A passphrase-sealed key (the UI asks for the passphrase and unwraps it with the core).
    Passphrase {
        /// Base64 of the FQW1 file.
        sealed: String,
    },
    /// Nothing yet.
    None,
}

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let d = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod os {
    use fq_core::crypto::SecretKey;
    use fq_core::keystore::{KeyStore, OsKeyStore};

    pub fn load() -> Result<Option<Vec<u8>>, String> {
        OsKeyStore::new()
            .load()
            .map(|k| k.map(|k| k.as_bytes().to_vec()))
            .map_err(|e| e.to_string())
    }
    pub fn store(key: &[u8]) -> Result<(), String> {
        let b: [u8; 32] = key.try_into().map_err(|_| "a master key is 32 bytes")?;
        let ks = OsKeyStore::new();
        ks.store(&SecretKey::from_bytes(b))
            .map_err(|e| e.to_string())?;
        match ks.load() {
            Ok(Some(back)) if back.as_bytes() == &b => Ok(()),
            _ => Err("the system keystore didn't keep the key".into()),
        }
    }
    pub fn delete() {
        let _ = OsKeyStore::new().delete();
    }
}

#[cfg(target_os = "android")]
use crate::android as os;

#[cfg(target_os = "ios")]
mod os {
    // iOS is the SwiftUI app (0.3.0); this shell isn't built for it.
    pub fn load() -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    pub fn store(_: &[u8]) -> Result<(), String> {
        Err("keystore-unavailable".into())
    }
    pub fn delete() {}
}

/// Reads whatever key is stored (the sealed file wins: it means a passphrase lock is on).
pub fn load_from(
    dir: &Path,
    keystore: impl Fn() -> Result<Option<Vec<u8>>, String>,
) -> Result<Stored, String> {
    if let Ok(sealed) = std::fs::read(dir.join(SEALED)) {
        return Ok(Stored::Passphrase {
            sealed: B64.encode(sealed),
        });
    }
    Ok(match keystore()? {
        Some(k) => Stored::Keystore { key: B64.encode(k) },
        None => Stored::None,
    })
}

/// Writes a sealed key file readable only by this user.
pub fn write_sealed(dir: &Path, sealed: &[u8]) -> Result<(), String> {
    write_file_0600(&dir.join(SEALED), sealed)
}

/// Writes a file readable only by this user (through a temporary name).
pub fn write_file_0600(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// The master key when it can be used without the person (no passphrase or biometric lock):
/// for background work.
pub fn unattended_key(dir: &Path) -> Result<Option<Vec<u8>>, String> {
    if dir.join(SEALED).exists() {
        return Ok(None);
    }
    #[cfg(target_os = "android")]
    if crate::android::biometric_enabled() {
        return Ok(None);
    }
    os::load()
}

/// `key_load`: the stored key.
/// Async (off the UI thread): the Android check and Windows Hello / Touch ID show a prompt.
#[tauri::command]
pub async fn key_load(app: tauri::AppHandle) -> Result<Stored, String> {
    let dir = data_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !dir.join(SEALED).exists() && crate::unlock::required(&dir) {
            crate::unlock::verify("Unlock your closet")?;
        }
        load_from(&dir, os::load)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether this device offers a fingerprint/face/system check for unlocking.
#[tauri::command]
pub fn biometric_available() -> bool {
    #[cfg(target_os = "android")]
    return crate::android::biometric_available();
    #[cfg(not(target_os = "android"))]
    crate::unlock::available()
}

/// `key_store`: keeps a raw key in the keystore (`sealed: false`) or a passphrase-sealed key in
/// the file (`sealed: true`). Errors with `keystore-unavailable` when there's no keystore, so the
/// UI can ask for a passphrase.
///
/// `biometric: true` (with a raw key) asks for a fingerprint, face or system check every time the
/// key is used: on Android the key is wrapped by a Keystore key bound to that check; on Windows
/// (Hello) and macOS (Touch ID or the login password) the app asks the system to verify the
/// person before reading the key from the keystore.
#[tauri::command]
pub async fn key_store(
    app: tauri::AppHandle,
    bytes: String,
    sealed: bool,
    biometric: Option<bool>,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    let b = zeroize::Zeroizing::new(B64.decode(bytes).map_err(|e| e.to_string())?);
    let biometric = biometric.unwrap_or(false) && !sealed;
    tauri::async_runtime::spawn_blocking(move || {
        if sealed {
            write_sealed(&dir, &b)?;
            os::delete();
            crate::unlock::set_required(&dir, false);
            return Ok(());
        }
        #[cfg(target_os = "android")]
        if biometric {
            crate::android::store_biometric(&b)?;
            let _ = std::fs::remove_file(dir.join(SEALED));
            return Ok(());
        }
        if biometric {
            crate::unlock::verify("Use this to unlock your closet")?;
        }
        os::store(&b).map_err(|e| format!("keystore-unavailable: {e}"))?;
        let _ = std::fs::remove_file(dir.join(SEALED));
        crate::unlock::set_required(&dir, biometric);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `key_forget`: removes the key from both places.
#[tauri::command]
pub fn key_forget(app: tauri::AppHandle) -> Result<(), String> {
    let dir = data_dir(&app)?;
    os::delete();
    crate::unlock::set_required(&dir, false);
    match std::fs::remove_file(dir.join(SEALED)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_file_means_a_passphrase_lock() {
        let dir = tempfile::tempdir().unwrap();
        let ks = || Ok(Some(vec![7u8; 32]));
        assert_eq!(
            load_from(dir.path(), ks).unwrap(),
            Stored::Keystore {
                key: B64.encode([7u8; 32])
            }
        );
        assert_eq!(load_from(dir.path(), || Ok(None)).unwrap(), Stored::None);
        write_sealed(dir.path(), b"FQW1...").unwrap();
        assert_eq!(
            load_from(dir.path(), ks).unwrap(),
            Stored::Passphrase {
                sealed: B64.encode(b"FQW1...")
            }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(SEALED))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }
}
