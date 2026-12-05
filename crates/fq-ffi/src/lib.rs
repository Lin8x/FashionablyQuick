//! The FashionablyQuick core for Swift (the iPhone and iPad app), through UniFFI.
//!
//! It offers the same operations as the web worker and the Tauri apps: a [`Closet`] whose
//! [`Closet::call`] takes a method name, up to three string arguments and some bytes (the table in
//! `fq_wasm::api::Closet::dispatch`), plus the key and passphrase helpers. JSON goes in and out as
//! strings, so the Swift side decodes it with `Codable`.
//!
//! Generate the Swift bindings with
//! `cargo run -p fq-ffi --features bindgen --bin uniffi-bindgen -- generate --library <lib> --language swift --out-dir <dir>`
//! (scripts/build.sh ios does it).

// UniFFI generates the `extern "C"` glue; the code written here is safe Rust.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

/// A failed call, with a message meant for people.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FqError {
    /// Anything the core refused or couldn't do.
    #[error("{message}")]
    Failed {
        /// What went wrong.
        message: String,
    },
}

impl From<String> for FqError {
    fn from(message: String) -> Self {
        FqError::Failed { message }
    }
}

/// What a call returns.
#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum Reply {
    /// JSON or plain text.
    Text {
        /// The text.
        value: String,
    },
    /// Bytes (photos, backups).
    Bytes {
        /// The bytes.
        value: Vec<u8>,
    },
    /// A yes/no answer.
    Flag {
        /// The answer.
        value: bool,
    },
    /// Nothing.
    Nothing,
}

impl From<fq_wasm::api::Reply> for Reply {
    fn from(r: fq_wasm::api::Reply) -> Self {
        use fq_wasm::api::Reply as R;
        match r {
            R::Text(value) => Reply::Text { value },
            R::Bytes(value) => Reply::Bytes { value },
            R::Bool(value) => Reply::Flag { value },
            R::Null => Reply::Nothing,
        }
    }
}

/// The core's version.
#[uniffi::export]
pub fn version() -> String {
    fq_core::VERSION.to_owned()
}

/// A new random 32-byte master key.
#[uniffi::export]
pub fn new_master() -> Result<Vec<u8>, FqError> {
    Ok(fq_wasm::api::new_master()?)
}

/// Seals a master key with a passphrase (FQW1, Argon2id ≥ 256 MiB).
#[uniffi::export]
pub fn wrap_master(master: Vec<u8>, passphrase: String) -> Result<Vec<u8>, FqError> {
    Ok(fq_wasm::api::wrap_master(&master, &passphrase)?)
}

/// Opens a master key sealed with [`wrap_master`].
#[uniffi::export]
pub fn unwrap_master(sealed: Vec<u8>, passphrase: String) -> Result<Vec<u8>, FqError> {
    Ok(fq_wasm::api::unwrap_master(&sealed, &passphrase)?)
}

/// Passphrase strength as JSON (`score` 0 to 4, `warning`).
#[uniffi::export]
pub fn strength(passphrase: String) -> Result<String, FqError> {
    Ok(fq_wasm::api::strength(&passphrase)?)
}

/// Categories and styles as JSON.
#[uniffi::export]
pub fn taxonomy() -> Result<String, FqError> {
    Ok(fq_wasm::api::taxonomy()?)
}

/// The palette of an isolated RGBA image, as JSON.
#[uniffi::export]
pub fn palette(rgba: Vec<u8>, width: u32, height: u32) -> Result<String, FqError> {
    Ok(fq_wasm::api::palette(&rgba, width, height)?)
}

/// A new device identity for pairing with an existing closet, as JSON: `sealed` (the identity,
/// sealed with `master`), `public`, `fingerprint` and `device`.
#[uniffi::export]
pub fn pending_identity(master: Vec<u8>) -> Result<String, FqError> {
    Ok(fq_wasm::api::pending_identity(&master)?)
}

/// Signs a relay sign-in challenge with a pending (not yet joined) identity.
#[uniffi::export]
pub fn sign_pending(master: Vec<u8>, sealed: Vec<u8>, nonce: String) -> Result<Vec<u8>, FqError> {
    Ok(fq_wasm::api::sign_pending(&master, &sealed, &nonce)?)
}

/// The ID of an original photo's background-removed cut-out: the same on every device (the web
/// app computes it the same way), so synced devices find each other's cut-outs.
#[uniffi::export]
pub fn cutout_id(original_id: String) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::digest(format!("{original_id}:cutout").as_bytes());
    h[6] = (h[6] & 0x0f) | 0x40;
    h[8] = (h[8] & 0x3f) | 0x80;
    let x = hex::encode(&h[..16]);
    format!(
        "{}-{}-{}-{}-{}",
        &x[..8],
        &x[8..12],
        &x[12..16],
        &x[16..20],
        &x[20..32]
    )
}

/// An open closet on this device.
#[derive(uniffi::Object)]
pub struct Closet {
    inner: Mutex<fq_wasm::api::Closet>,
}

#[uniffi::export]
impl Closet {
    /// Creates a closet in the folder `path`.
    #[uniffi::constructor]
    pub fn create(
        path: String,
        master: Vec<u8>,
        device_name: String,
    ) -> Result<Arc<Self>, FqError> {
        Ok(Arc::new(Closet {
            inner: Mutex::new(fq_wasm::api::Closet::create(&path, &master, &device_name)?),
        }))
    }

    /// Joins an existing closet: the pending identity, the inviting device's public identity and
    /// its signed invitation (from the relay mailbox).
    #[uniffi::constructor]
    pub fn join(
        path: String,
        master: Vec<u8>,
        sealed_identity: Vec<u8>,
        inviter_public: Vec<u8>,
        invitation: Vec<u8>,
    ) -> Result<Arc<Self>, FqError> {
        Ok(Arc::new(Closet {
            inner: Mutex::new(fq_wasm::api::Closet::join(
                &path,
                &master,
                &sealed_identity,
                &inviter_public,
                &invitation,
            )?),
        }))
    }

    /// Opens the closet in the folder `path`.
    #[uniffi::constructor]
    pub fn open(path: String, master: Vec<u8>) -> Result<Arc<Self>, FqError> {
        Ok(Arc::new(Closet {
            inner: Mutex::new(fq_wasm::api::Closet::open(&path, &master)?),
        }))
    }

    /// Calls a method by name (items, putItem, generate, backup, photo, ...).
    pub fn call(
        &self,
        method: String,
        a: Option<String>,
        b: Option<String>,
        c: Option<String>,
        bytes: Option<Vec<u8>>,
    ) -> Result<Reply, FqError> {
        let mut closet = self
            .inner
            .lock()
            .map_err(|_| FqError::from("the closet is busy".to_string()))?;
        Ok(closet.dispatch(&method, a, b, c, bytes)?.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutout_ids_match_the_web_app() {
        // Computed with the web app's cutoutId (web/src/processing.ts).
        assert_eq!(
            cutout_id("0b6a4c3e-6a0e-4c5b-9a3e-1f2d3c4b5a69".into()),
            "0ee14f6b-13c5-4c67-bcf5-3aad2a5f499b"
        );
    }

    #[test]
    fn a_closet_works_through_the_ffi() {
        let dir = std::env::temp_dir().join(format!("fq-ffi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("closet").display().to_string();
        let master = new_master().unwrap();
        let c = Closet::create(path.clone(), master.clone(), "iPhone".into()).unwrap();
        let item = r#"{"id":"0b6a4c3e-6a0e-4c5b-9a3e-1f2d3c4b5a69","name":"Linen shirt","categoryId":"tops"}"#;
        assert!(matches!(
            c.call("putItem".into(), Some(item.into()), None, None, None)
                .unwrap(),
            Reply::Text { .. }
        ));
        drop(c);
        let c = Closet::open(path, master).unwrap();
        match c.call("items".into(), None, None, None, None).unwrap() {
            Reply::Text { value } => assert!(value.contains("Linen shirt")),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            c.call("backup".into(), None, None, None, None).unwrap(),
            Reply::Bytes { .. }
        ));
        assert!(c.call("nope".into(), None, None, None, None).is_err());
        // Pairing: a second device joins from the first one's invitation.
        let master_b = new_master().unwrap();
        let pending = pending_identity(master_b.clone()).unwrap();
        let v: serde_json::Value = serde_json::from_str(&pending).unwrap();
        let bytes = |k: &str| -> Vec<u8> {
            v[k].as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as u8)
                .collect()
        };
        assert!(
            !sign_pending(master_b.clone(), bytes("sealed"), "nonce".into())
                .unwrap()
                .is_empty()
        );
        let invitation = match c
            .call(
                "invite".into(),
                Some("Phone".into()),
                None,
                None,
                Some(bytes("public")),
            )
            .unwrap()
        {
            Reply::Bytes { value } => value,
            other => panic!("{other:?}"),
        };
        let owner: serde_json::Value =
            match c.call("identity".into(), None, None, None, None).unwrap() {
                Reply::Text { value } => serde_json::from_str(&value).unwrap(),
                other => panic!("{other:?}"),
            };
        let owner_public: Vec<u8> = owner["public"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as u8)
            .collect();
        let path_b = dir.join("closet-b").display().to_string();
        let b = Closet::join(path_b, master_b, bytes("sealed"), owner_public, invitation).unwrap();
        assert!(matches!(
            b.call("identity".into(), None, None, None, None).unwrap(),
            Reply::Text { .. }
        ));
        let sealed = wrap_master(vec![7; 32], "correct horse battery staple".into()).unwrap();
        assert_eq!(
            unwrap_master(sealed, "correct horse battery staple".into()).unwrap(),
            vec![7; 32]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
