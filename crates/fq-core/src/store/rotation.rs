//! Rotating the collection key when a device is removed.
//!
//! A key update is a new collection key sealed to every remaining device and signed by the
//! device that rotated:
//!
//! ```text
//! "FQR1" | u16 signature length | hybrid signature ("key-update") | payload JSON
//! payload = { collection, epoch, keyId, entries: { <device id>: base64(sealed to that device) } }
//! sealed plaintext = u32 epoch | 32-byte key       (context "key-update/<collection>")
//! ```
//!
//! From then on new data is sealed with the new key. The removed device keeps what it already
//! had, but can't read anything written after the rotation.

use super::{Replica, StoreError, meta_set, save_keys};
use crate::crypto::SecretKey;
use crate::crypto::identity::{HybridSignature, seal_to};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use rusqlite::params;
use std::collections::BTreeMap;

/// Magic for a key update.
pub const MAGIC: &[u8; 4] = b"FQR1";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    collection: String,
    epoch: u32,
    key_id: String,
    entries: BTreeMap<String, String>,
}

/// A message waiting to go to the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// Message ID.
    pub id: String,
    /// `keys` (key update), `share-key:<friend device>` (share invitation), `share:<share id>`
    /// (share package) or `share-revoke:<share id>` (revocation notice).
    pub kind: String,
    /// The bytes to upload.
    pub body: Vec<u8>,
}

impl Replica {
    pub(super) fn queue_message(&mut self, kind: &str, body: &[u8]) -> Result<String, StoreError> {
        let id = crate::sync::new_op_id();
        self.conn.execute(
            "INSERT INTO messages(id,kind,body,created_ms) VALUES(?,?,?,?)",
            params![id, kind, body, self.now() as i64],
        )?;
        Ok(id)
    }

    /// Messages not yet sent to the relay, oldest first.
    pub fn outgoing(&self) -> Result<Vec<Outgoing>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind, body FROM messages WHERE sent=0 ORDER BY created_ms, id")?;
        Ok(stmt
            .query_map([], |r| {
                Ok(Outgoing {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    body: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Marks messages as delivered.
    pub fn mark_messages_sent(&mut self, ids: &[String]) -> Result<(), StoreError> {
        for id in ids {
            self.conn
                .execute("UPDATE messages SET sent=1 WHERE id=?", [id])?;
        }
        Ok(())
    }

    /// The current key generation.
    pub fn key_epoch(&self) -> u32 {
        self.keys.epoch()
    }

    /// Makes a new collection key, seals it to every remaining device, and queues the key update.
    pub fn rotate_key(&mut self) -> Result<(), StoreError> {
        let epoch = self.keys.epoch() + 1;
        let key = SecretKey::generate()?;
        let context = format!("key-update/{}", self.collection);
        let plain = zeroize::Zeroizing::new([&epoch.to_be_bytes()[..], key.as_bytes()].concat());
        let mut entries = BTreeMap::new();
        for d in self.devices()? {
            if d.revoked || d.id == self.device {
                continue;
            }
            entries.insert(
                d.id.clone(),
                B64.encode(seal_to(&d.public, &context, &plain)?),
            );
        }
        let payload = serde_json::to_vec(&Payload {
            collection: self.collection.clone(),
            epoch,
            key_id: key.key_id().to_string(),
            entries,
        })
        .map_err(|_| StoreError::Damaged("key update"))?;
        let sig = self
            .identity
            .sign("key-update", &[&MAGIC[..], &payload].concat())?
            .to_bytes();
        let msg = [
            &MAGIC[..],
            &(sig.len() as u16).to_be_bytes(),
            &sig,
            &payload,
        ]
        .concat();
        self.keys.add(epoch, key);
        save_keys(&self.conn, &self.master, &self.collection, &self.keys)?;
        meta_set(&self.conn, "key_epoch", &epoch.to_be_bytes())?;
        self.queue_message("keys", &msg)?;
        Ok(())
    }

    /// Takes in a key update from paired device `sender`. Returns `false` when it holds no key
    /// for this device (this device was removed). Batches waiting for the new key are retried.
    pub fn receive_key_update(&mut self, sender: &str, bytes: &[u8]) -> Result<bool, StoreError> {
        let public = self
            .device_public(sender)?
            .ok_or_else(|| StoreError::UnknownDevice(sender.into()))?;
        if bytes.len() < 6 || &bytes[..4] != MAGIC {
            return Err(StoreError::Damaged("key update"));
        }
        let n = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        if bytes.len() < 6 + n {
            return Err(StoreError::Damaged("key update"));
        }
        let sig = HybridSignature::from_bytes(&bytes[6..6 + n])?;
        let payload = &bytes[6 + n..];
        public.verify("key-update", &[&MAGIC[..], payload].concat(), &sig)?;
        let p: Payload =
            serde_json::from_slice(payload).map_err(|_| StoreError::Damaged("key update"))?;
        if p.collection != self.collection {
            return Err(StoreError::Damaged("key update for another closet"));
        }
        let Some(sealed) = p.entries.get(&self.device) else {
            return Ok(false);
        };
        let sealed = B64
            .decode(sealed)
            .map_err(|_| StoreError::Damaged("key update"))?;
        let plain = zeroize::Zeroizing::new(
            self.identity
                .open_from(&format!("key-update/{}", self.collection), &sealed)?,
        );
        if plain.len() != 36
            || u32::from_be_bytes(plain[..4].try_into().expect("4 bytes")) != p.epoch
        {
            return Err(StoreError::Damaged("key update"));
        }
        let key = SecretKey::from_bytes(plain[4..].try_into().expect("32 bytes"));
        if key.key_id().to_string() != p.key_id {
            return Err(StoreError::Damaged("key update"));
        }
        if self.keys.add(p.epoch, key) {
            save_keys(&self.conn, &self.master, &self.collection, &self.keys)?;
            self.retry_held()?;
        }
        Ok(true)
    }
}
