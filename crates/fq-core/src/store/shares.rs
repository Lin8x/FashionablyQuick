//! Read-only shares with friends.
//!
//! The owner picks what to share (everything, or chosen items and outfits) and which of the
//! friend's devices may read it. A share has its own random key. Each friend device gets an
//! invitation with that key sealed to it (X-Wing) and signed by the owner's device. The owner's
//! devices publish packages: a snapshot of the shared records encrypted with the share key (in
//! the backup format) and signed. The relay only ever holds ciphertext.
//!
//! ```text
//! invitation = u32 signature length | signature ("share-invite", over the rest) | rest
//!              rest = share ID (36 ASCII) | sealed to the friend device
//!              (context "share-invite/<share id>"; JSON: shareId, name, key, ownerDevices)
//! package    = "FQH1" | u16 signature length | signature ("share-package") | rest
//!              rest = share ID (36 ASCII) | u64 sequence | FQB1 backup with a key slot for the share key
//! revocation = "FQX1" | u16 signature length | signature ("share-revoke") | share ID
//! ```
//!
//! Queued for the relay as `share-key:<friend device>`, `share:<share id>` and
//! `share-revoke:<share id>` ([`Replica::outgoing`]).
//!
//! Shares never include measurements, wear history or preferences. Outfits bring the items and
//! photos they show. Revoking stops new packages and asks the friend's app to delete its copy;
//! nothing can make a friend forget what they already saw.

use super::{Replica, StoreError};
use crate::backup::{self, SlotKey, Snapshot, Unlock};
use crate::crypto::SecretKey;
use crate::crypto::identity::{HybridSignature, PublicIdentity, seal_to};
use crate::sync::batch::device_id;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Magic for a share package.
pub const PACKAGE_MAGIC: &[u8; 4] = b"FQH1";
/// Magic for a share revocation.
pub const REVOKE_MAGIC: &[u8; 4] = b"FQX1";

/// What a share includes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShareScope {
    /// Every item and outfit.
    Everything,
    /// Chosen items and outfits (outfits bring the items they show).
    Selected {
        /// Item IDs.
        items: Vec<String>,
        /// Outfit IDs.
        outfits: Vec<String>,
    },
}

/// A share this closet gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    /// Share ID.
    pub id: String,
    /// Display name ("For Sam").
    pub name: String,
    /// What it includes.
    pub scope: ShareScope,
    /// The friend devices that can read it.
    pub friend_devices: Vec<PublicIdentity>,
    /// Revoked.
    pub revoked: bool,
}

/// A share received from a friend.
#[derive(Debug, Clone, PartialEq)]
pub struct ReceivedShare {
    /// Share ID.
    pub id: String,
    /// The name the owner gave it.
    pub name: String,
    /// Sequence of the latest package received, if any.
    pub sequence: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InvitePayload {
    share_id: String,
    name: String,
    key: String,
    owner_devices: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    share_id: String,
    name: String,
    key: String,
    owner_devices: Vec<String>,
    sequence: Option<u64>,
    package: Option<String>,
}

fn signed(magic: &[u8; 4], sig: &[u8], rest: &[u8]) -> Vec<u8> {
    [&magic[..], &(sig.len() as u16).to_be_bytes(), sig, rest].concat()
}

fn split_signed<'a>(
    magic: &[u8; 4],
    bytes: &'a [u8],
) -> Result<(HybridSignature, &'a [u8]), StoreError> {
    if bytes.len() < 6 || &bytes[..4] != magic {
        return Err(StoreError::Damaged("share message"));
    }
    let n = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if bytes.len() < 6 + n {
        return Err(StoreError::Damaged("share message"));
    }
    Ok((
        HybridSignature::from_bytes(&bytes[6..6 + n])?,
        &bytes[6 + n..],
    ))
}

impl Replica {
    /// Shares in this closet (given to friends).
    pub fn shares(&self) -> Result<Vec<Share>, StoreError> {
        let mut out = Vec::new();
        for (id, obj, deleted) in self.materialized("share")? {
            if deleted {
                continue;
            }
            let scope = obj
                .get("scope")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(ShareScope::Selected {
                    items: vec![],
                    outfits: vec![],
                });
            let friend_devices = obj
                .get("friendDevices")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| {
                            v.as_str()
                                .and_then(|s| B64.decode(s).ok())
                                .and_then(|b| PublicIdentity::from_bytes(&b).ok())
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(Share {
                id,
                name: obj
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                scope,
                friend_devices,
                revoked: obj.get("revoked").and_then(Value::as_bool).unwrap_or(false),
            });
        }
        Ok(out)
    }

    fn share_key(&self, id: &str) -> Result<SecretKey, StoreError> {
        let (_, obj, _) = self
            .materialized("share")?
            .into_iter()
            .find(|(i, _, d)| i == id && !d)
            .ok_or(StoreError::NotFound)?;
        let raw = obj
            .get("key")
            .and_then(Value::as_str)
            .and_then(|s| B64.decode(s).ok())
            .ok_or(StoreError::Damaged("share key"))?;
        Ok(SecretKey::from_bytes(
            raw.as_slice()
                .try_into()
                .map_err(|_| StoreError::Damaged("share key"))?,
        ))
    }

    /// Creates a share for a friend's devices (whose fingerprints the person checked), queues an
    /// invitation for each device and the first package. Returns the share ID.
    pub fn create_share(
        &mut self,
        name: &str,
        scope: ShareScope,
        friend_devices: &[PublicIdentity],
    ) -> Result<String, StoreError> {
        if friend_devices.is_empty() {
            return Err(StoreError::Setup(
                "choose at least one of your friend's devices",
            ));
        }
        let id = crate::domain::new_id();
        let key = SecretKey::generate()?;
        let mut f = Map::new();
        f.insert(
            "name".into(),
            Value::String(name.chars().take(80).collect()),
        );
        f.insert(
            "scope".into(),
            serde_json::to_value(&scope).map_err(|_| StoreError::Damaged("share"))?,
        );
        f.insert("key".into(), Value::String(B64.encode(key.as_bytes())));
        f.insert(
            "friendDevices".into(),
            Value::Array(
                friend_devices
                    .iter()
                    .map(|p| Value::String(B64.encode(p.to_bytes())))
                    .collect(),
            ),
        );
        f.insert("revoked".into(), Value::Bool(false));
        self.put_fields("share", &id, f)?;
        let owner_devices: Vec<String> = self
            .devices()?
            .into_iter()
            .filter(|d| !d.revoked)
            .map(|d| B64.encode(d.public.to_bytes()))
            .collect();
        let payload = zeroize::Zeroizing::new(
            serde_json::to_vec(&InvitePayload {
                share_id: id.clone(),
                name: name.chars().take(80).collect(),
                key: B64.encode(key.as_bytes()),
                owner_devices,
            })
            .map_err(|_| StoreError::Damaged("share"))?,
        );
        for friend in friend_devices {
            let sealed = seal_to(friend, &format!("share-invite/{id}"), &payload)?;
            let rest = [id.as_bytes(), &sealed].concat();
            let sig = self.identity.sign("share-invite", &rest)?.to_bytes();
            let invite = [&(sig.len() as u32).to_be_bytes()[..], &sig, &rest].concat();
            self.queue_message(&format!("share-key:{}", device_id(friend)), &invite)?;
        }
        self.publish_share(&id)?;
        Ok(id)
    }

    /// What a share would contain now.
    pub fn share_snapshot(&self, id: &str) -> Result<Snapshot, StoreError> {
        let share = self
            .shares()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(StoreError::NotFound)?;
        let full = self.snapshot()?;
        let (items, outfits): (Vec<_>, Vec<_>) = match &share.scope {
            ShareScope::Everything => (full.items, full.outfits),
            ShareScope::Selected { items, outfits } => {
                let outfits: Vec<_> = full
                    .outfits
                    .into_iter()
                    .filter(|o| outfits.contains(&o.id))
                    .collect();
                let wanted: std::collections::HashSet<&String> = items
                    .iter()
                    .chain(outfits.iter().flat_map(|o| &o.item_ids))
                    .collect();
                (
                    full.items
                        .into_iter()
                        .filter(|i| wanted.contains(&i.id))
                        .collect(),
                    outfits,
                )
            }
        };
        let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        let photos = full
            .photos
            .into_iter()
            .filter(|p| ids.contains(p.item_id.as_str()))
            .collect();
        Ok(Snapshot {
            items,
            outfits,
            profile: None,
            wear: vec![],
            preferences: None,
            photos,
        })
    }

    /// Queues a fresh package for a share (after the shared records change).
    pub fn publish_share(&mut self, id: &str) -> Result<(), StoreError> {
        let key = self.share_key(id)?;
        if self.shares()?.iter().any(|s| s.id == id && s.revoked) {
            return Err(StoreError::Setup("that share was revoked"));
        }
        let snap = self.share_snapshot(id)?;
        let body = backup::seal(&snap, &[SlotKey::Key(&key)], self.now())
            .map_err(|_| StoreError::Damaged("share package"))?;
        let seq = self.clock.tick(self.now());
        let rest = [
            id.as_bytes(),
            &(seq.wall_ms.saturating_mul(1024) + u64::from(seq.counter.min(1023))).to_be_bytes(),
            &body,
        ]
        .concat();
        let sig = self.identity.sign("share-package", &rest)?.to_bytes();
        self.queue_message(&format!("share:{id}"), &signed(PACKAGE_MAGIC, &sig, &rest))?;
        Ok(())
    }

    /// Revokes a share: no more packages, and a signed notice asks the friend's app to delete its
    /// copy. Send the queued notice to the relay so it also drops the stored package.
    pub fn revoke_share(&mut self, id: &str) -> Result<(), StoreError> {
        let mut f = Map::new();
        f.insert("revoked".into(), Value::Bool(true));
        f.insert("key".into(), Value::String(String::new()));
        self.put_fields("share", id, f)?;
        let sig = self
            .identity
            .sign("share-revoke", id.as_bytes())?
            .to_bytes();
        self.queue_message(
            &format!("share-revoke:{id}"),
            &signed(REVOKE_MAGIC, &sig, id.as_bytes()),
        )?;
        Ok(())
    }

    // ------------------------------------------------------------------ the friend's side

    fn load_received(&self, id: &str) -> Result<Option<Received>, StoreError> {
        let data: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT data FROM received_shares WHERE share_id=?",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(data) = data else { return Ok(None) };
        let json = self.keys.open_record("received-share", id, &data)?;
        Ok(Some(
            serde_json::from_slice(&json).map_err(|_| StoreError::Damaged("received share"))?,
        ))
    }

    fn save_received(&self, r: &Received) -> Result<(), StoreError> {
        let json = serde_json::to_vec(r).map_err(|_| StoreError::Damaged("received share"))?;
        let sealed = self
            .keys
            .seal_record("received-share", &r.share_id, &json)?;
        self.conn.execute(
            "INSERT INTO received_shares(share_id,data) VALUES(?,?) ON CONFLICT(share_id) DO UPDATE SET data=excluded.data",
            params![r.share_id, sealed],
        )?;
        Ok(())
    }

    /// Accepts a share invitation from a friend's device (whose fingerprint the person checked).
    pub fn accept_share(
        &mut self,
        owner: &PublicIdentity,
        invitation: &[u8],
    ) -> Result<String, StoreError> {
        if invitation.len() < 4 {
            return Err(StoreError::Damaged("share invitation"));
        }
        let n = u32::from_be_bytes(invitation[..4].try_into().expect("4 bytes")) as usize;
        if invitation.len() < 4 + n {
            return Err(StoreError::Damaged("share invitation"));
        }
        let sig = HybridSignature::from_bytes(&invitation[4..4 + n])?;
        let rest = &invitation[4 + n..];
        owner.verify("share-invite", rest, &sig)?;
        if rest.len() < 36 {
            return Err(StoreError::Damaged("share invitation"));
        }
        let id = std::str::from_utf8(&rest[..36])
            .map_err(|_| StoreError::Damaged("share invitation"))?;
        let plain = zeroize::Zeroizing::new(
            self.identity
                .open_from(&format!("share-invite/{id}"), &rest[36..])?,
        );
        let p: InvitePayload =
            serde_json::from_slice(&plain).map_err(|_| StoreError::Damaged("share invitation"))?;
        if p.share_id != id {
            return Err(StoreError::Damaged("share invitation"));
        }
        let owner_b64 = B64.encode(owner.to_bytes());
        let mut owner_devices = p.owner_devices;
        if !owner_devices.contains(&owner_b64) {
            owner_devices.push(owner_b64);
        }
        self.save_received(&Received {
            share_id: p.share_id.clone(),
            name: p.name,
            key: p.key,
            owner_devices,
            sequence: None,
            package: None,
        })?;
        Ok(p.share_id)
    }

    /// Shares received from friends.
    pub fn shared_with_me(&self) -> Result<Vec<ReceivedShare>, StoreError> {
        let ids: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT share_id FROM received_shares ORDER BY share_id")?;
            stmt.query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        let mut out = Vec::new();
        for id in ids {
            if let Some(r) = self.load_received(&id)? {
                out.push(ReceivedShare {
                    id: r.share_id,
                    name: r.name,
                    sequence: r.sequence,
                });
            }
        }
        Ok(out)
    }

    /// Takes in a share package and returns the shared closet (read-only). Older packages than
    /// the one already held are refused, so the relay can't roll a share back.
    pub fn receive_share_package(&mut self, bytes: &[u8]) -> Result<Snapshot, StoreError> {
        let (sig, rest) = split_signed(PACKAGE_MAGIC, bytes)?;
        if rest.len() < 44 {
            return Err(StoreError::Damaged("share package"));
        }
        let id = std::str::from_utf8(&rest[..36])
            .map_err(|_| StoreError::Damaged("share package"))?
            .to_owned();
        let seq = u64::from_be_bytes(rest[36..44].try_into().expect("8 bytes"));
        let mut r = self.load_received(&id)?.ok_or(StoreError::NotFound)?;
        let trusted = r
            .owner_devices
            .iter()
            .filter_map(|b| B64.decode(b).ok())
            .filter_map(|b| PublicIdentity::from_bytes(&b).ok());
        let mut ok = false;
        for p in trusted {
            if p.verify("share-package", rest, &sig).is_ok() {
                ok = true;
                break;
            }
        }
        if !ok {
            return Err(StoreError::Crypto(crate::crypto::CryptoError::BadSignature));
        }
        if r.sequence.is_some_and(|have| seq <= have) {
            return Err(StoreError::Damaged(
                "an older share package than the one already received",
            ));
        }
        let key = B64
            .decode(&r.key)
            .map_err(|_| StoreError::Damaged("share key"))?;
        let key = SecretKey::from_bytes(
            key.as_slice()
                .try_into()
                .map_err(|_| StoreError::Damaged("share key"))?,
        );
        let (snap, _) = backup::open(&rest[44..], Unlock::Key(&key))
            .map_err(|_| StoreError::Damaged("share package contents"))?;
        r.sequence = Some(seq);
        r.package = Some(B64.encode(&rest[44..]));
        self.save_received(&r)?;
        Ok(snap)
    }

    /// The latest copy of a received share, if a package has arrived.
    pub fn shared_snapshot(&self, id: &str) -> Result<Option<Snapshot>, StoreError> {
        let Some(r) = self.load_received(id)? else {
            return Ok(None);
        };
        let (Some(pkg), Ok(key)) = (r.package, B64.decode(&r.key)) else {
            return Ok(None);
        };
        let key = SecretKey::from_bytes(
            key.as_slice()
                .try_into()
                .map_err(|_| StoreError::Damaged("share key"))?,
        );
        let bytes = B64
            .decode(pkg)
            .map_err(|_| StoreError::Damaged("share package"))?;
        Ok(Some(
            backup::open(&bytes, Unlock::Key(&key))
                .map_err(|_| StoreError::Damaged("share package"))?
                .0,
        ))
    }

    /// Takes in a revocation: the received share and its copy are deleted. Returns whether a
    /// share was removed.
    pub fn receive_share_revocation(&mut self, bytes: &[u8]) -> Result<bool, StoreError> {
        let (sig, rest) = split_signed(REVOKE_MAGIC, bytes)?;
        let id = std::str::from_utf8(rest)
            .map_err(|_| StoreError::Damaged("share revocation"))?
            .to_owned();
        let Some(r) = self.load_received(&id)? else {
            return Ok(false);
        };
        let trusted = r
            .owner_devices
            .iter()
            .filter_map(|b| B64.decode(b).ok())
            .filter_map(|b| PublicIdentity::from_bytes(&b).ok());
        if !trusted
            .into_iter()
            .any(|p| p.verify("share-revoke", rest, &sig).is_ok())
        {
            return Err(StoreError::Crypto(crate::crypto::CryptoError::BadSignature));
        }
        self.conn
            .execute("DELETE FROM received_shares WHERE share_id=?", [&id])?;
        Ok(true)
    }

    /// Device ID of a public identity (for showing who a share came from).
    pub fn device_id_of(public: &PublicIdentity) -> String {
        device_id(public)
    }
}
