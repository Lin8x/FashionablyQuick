//! The FashionablyQuick core, compiled to WebAssembly for the web app.
//!
//! It runs in a dedicated Web Worker: OPFS's synchronous file handles (where the encrypted
//! SQLite database lives) are only available there, and crypto stays off the page's main
//! thread. Values cross the boundary as JSON strings and byte arrays.
//!
//! The browser has no OS keystore. The web app keeps the master key wrapped by a non-extractable
//! WebCrypto key in IndexedDB, and can additionally lock it with a passphrase
//! ([`wrap_master`] / [`unwrap_master`]).

use fq_core::crypto::SecretKey;
use fq_core::crypto::passphrase::{self, KdfParams};
use serde_json::Value;

/// A JavaScript-facing error: a message string.
pub type JsResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn to_json<T: serde::Serialize>(v: &T) -> JsResult<String> {
    serde_json::to_string(v).map_err(err)
}

/// Builds the version string and closet data JSON helpers; native-testable core of the bindings.
pub mod api {
    use super::*;
    use fq_core::backup::{self, SlotKey, Unlock};
    use fq_core::domain::generate::{GenerationRequest, generate};
    use fq_core::domain::{Item, Outfit, Profile, WearEvent};
    use fq_core::store::{Conflict, Replica};

    /// A new random master key (32 bytes) for a new closet.
    pub fn new_master() -> JsResult<Vec<u8>> {
        Ok(SecretKey::generate().map_err(err)?.as_bytes().to_vec())
    }

    fn master(bytes: &[u8]) -> JsResult<SecretKey> {
        let b: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "a master key is 32 bytes".to_string())?;
        Ok(SecretKey::from_bytes(b))
    }

    /// Locks a master key with a passphrase (Argon2id, at least 256 MiB, FQW1 format).
    pub fn wrap_master(master_key: &[u8], pass: &str) -> JsResult<Vec<u8>> {
        passphrase::seal(
            pass,
            &KdfParams::recommended(),
            b"fashionablyquick browser master key",
            master_key,
        )
        .map_err(err)
    }

    /// Unlocks a master key locked with [`wrap_master`].
    pub fn unwrap_master(sealed: &[u8], pass: &str) -> JsResult<Vec<u8>> {
        passphrase::open(pass, b"fashionablyquick browser master key", sealed).map_err(err)
    }

    /// Passphrase strength as JSON.
    pub fn strength(pass: &str) -> JsResult<String> {
        to_json(&passphrase::strength(pass, &["fashionablyquick"]))
    }

    /// Taxonomy: categories (id, label, slot) and built-in styles.
    pub fn taxonomy() -> JsResult<String> {
        let cats: Vec<Value> = fq_core::domain::CATEGORIES
            .iter()
            .map(|c| serde_json::json!({ "id": c.id, "label": c.label, "slot": c.slot }))
            .collect();
        to_json(&serde_json::json!({ "categories": cats, "styles": fq_core::domain::STYLES }))
    }

    /// Palette of an isolated (RGBA) image, as JSON.
    pub fn palette(rgba: &[u8], width: u32, height: u32) -> JsResult<String> {
        to_json(
            &fq_core::domain::palette::palette_from_pixels(rgba, width as usize, height as usize)
                .map_err(err)?,
        )
    }

    /// A device identity made before joining a closet: sealed under the master key (to keep in
    /// the browser's storage), with its public key and fingerprint to show for pairing.
    pub fn pending_identity(master_key: &[u8]) -> JsResult<String> {
        let id = fq_core::crypto::identity::DeviceIdentity::generate().map_err(err)?;
        let p = id.public();
        to_json(&serde_json::json!({
            "sealed": id.seal(&master(master_key)?).map_err(err)?,
            "public": p.to_bytes(),
            "fingerprint": p.fingerprint(),
            "device": fq_core::sync::batch::device_id(&p),
        }))
    }

    fn open_pending(
        master_key: &[u8],
        sealed: &[u8],
    ) -> JsResult<fq_core::crypto::identity::DeviceIdentity> {
        fq_core::crypto::identity::DeviceIdentity::open(&master(master_key)?, sealed).map_err(err)
    }

    /// Signs a relay challenge with a pending identity (a device waiting for its invitation).
    pub fn sign_pending(master_key: &[u8], sealed: &[u8], nonce: &str) -> JsResult<Vec<u8>> {
        let id = open_pending(master_key, sealed)?;
        Ok(id
            .sign(
                fq_core::sync::relay::AUTH_CONTEXT,
                &fq_core::sync::relay::auth_message(nonce),
            )
            .map_err(err)?
            .to_bytes())
    }

    /// A closet, open on this device.
    pub struct Closet {
        /// The replica.
        pub replica: Replica,
    }

    impl Closet {
        /// Creates a new closet named `name` (a folder in the origin's private storage).
        pub fn create(name: &str, master_key: &[u8], device_name: &str) -> JsResult<Closet> {
            Ok(Closet {
                replica: Replica::create(
                    std::path::Path::new(name),
                    &master(master_key)?,
                    device_name,
                )
                .map_err(err)?,
            })
        }

        /// Joins a closet with an invitation from `inviter_public`, using a pending identity.
        pub fn join(
            name: &str,
            master_key: &[u8],
            sealed_identity: &[u8],
            inviter_public: &[u8],
            invitation: &[u8],
        ) -> JsResult<Closet> {
            let id = open_pending(master_key, sealed_identity)?;
            let inviter = fq_core::crypto::identity::PublicIdentity::from_bytes(inviter_public)
                .map_err(err)?;
            Ok(Closet {
                replica: Replica::join(
                    std::path::Path::new(name),
                    &master(master_key)?,
                    id,
                    &inviter,
                    invitation,
                )
                .map_err(err)?,
            })
        }

        /// Opens an existing closet.
        pub fn open(name: &str, master_key: &[u8]) -> JsResult<Closet> {
            Ok(Closet {
                replica: Replica::open(std::path::Path::new(name), &master(master_key)?)
                    .map_err(err)?,
            })
        }

        /// Items as JSON.
        pub fn items(&self) -> JsResult<String> {
            to_json(&self.replica.items().map_err(err)?)
        }

        /// Saves an item from JSON (validated). Returns the saved item as JSON.
        pub fn put_item(&mut self, json: &str) -> JsResult<String> {
            let mut item: Item = serde_json::from_str(json).map_err(err)?;
            self.replica.put_item(&mut item).map_err(err)?;
            to_json(&item)
        }

        /// Outfits as JSON.
        pub fn outfits(&self) -> JsResult<String> {
            to_json(&self.replica.outfits().map_err(err)?)
        }

        /// Saves an outfit from JSON.
        pub fn put_outfit(&mut self, json: &str) -> JsResult<String> {
            let mut o: Outfit = serde_json::from_str(json).map_err(err)?;
            self.replica.put_outfit(&mut o).map_err(err)?;
            to_json(&o)
        }

        /// Wear history as JSON.
        pub fn wear(&self) -> JsResult<String> {
            to_json(&self.replica.wear_events().map_err(err)?)
        }

        /// Records a wear event from JSON.
        pub fn put_wear(&mut self, json: &str) -> JsResult<()> {
            let w: WearEvent = serde_json::from_str(json).map_err(err)?;
            self.replica.put_wear(&w).map(|_| ()).map_err(err)
        }

        /// The profile as JSON.
        pub fn profile(&self) -> JsResult<String> {
            to_json(&self.replica.profile().map_err(err)?)
        }

        /// Saves the profile from JSON.
        pub fn put_profile(&mut self, json: &str) -> JsResult<()> {
            let p: Profile = serde_json::from_str(json).map_err(err)?;
            self.replica.put_profile(&p).map(|_| ()).map_err(err)
        }

        /// Generation preferences as JSON.
        pub fn preferences(&self) -> JsResult<String> {
            to_json(&self.replica.preferences().map_err(err)?)
        }

        /// Saves generation preferences from JSON.
        pub fn put_preferences(&mut self, json: &str) -> JsResult<String> {
            let p: GenerationRequest = serde_json::from_str(json).map_err(err)?;
            self.replica.put_preferences(&p).map_err(err)?;
            to_json(&p)
        }

        /// Generates an outfit. `today` is the local date, `YYYY-MM-DD`.
        pub fn generate(&self, request_json: &str, today: &str) -> JsResult<String> {
            let req: GenerationRequest = serde_json::from_str(request_json).map_err(err)?;
            req.validate().map_err(err)?;
            let items = self.replica.items().map_err(err)?;
            match generate(&items, &req, today) {
                Ok(r) => to_json(&r),
                Err(e) => Err(format!("{}|{}", e.message_id(), e)),
            }
        }

        /// Deletes a record (it can be restored).
        pub fn delete(&mut self, kind: &str, id: &str) -> JsResult<()> {
            self.replica.delete(kind, id).map_err(err)
        }

        /// Restores a deleted record.
        pub fn restore(&mut self, kind: &str, id: &str) -> JsResult<()> {
            self.replica.restore(kind, id).map_err(err)
        }

        /// Conflicts as JSON.
        pub fn conflicts(&self) -> JsResult<String> {
            let list: Vec<Value> = self
                .replica
                .conflicts()
                .map_err(err)?
                .into_iter()
                .map(|c| match c {
                    Conflict::Field { kind, record, field, current, other, other_device } => serde_json::json!({
                        "type": "field", "kind": kind, "record": record, "field": field,
                        "current": current, "other": other, "otherDevice": other_device,
                    }),
                    Conflict::EditedAfterDelete { kind, record, device } => serde_json::json!({
                        "type": "editedAfterDelete", "kind": kind, "record": record, "device": device,
                    }),
                })
                .collect();
            to_json(&list)
        }

        /// Resolves a field conflict by writing `value_json` to the field.
        pub fn set_field(
            &mut self,
            kind: &str,
            id: &str,
            field: &str,
            value_json: &str,
        ) -> JsResult<()> {
            let v: Value = serde_json::from_str(value_json).map_err(err)?;
            self.replica.set_field(kind, id, field, v).map_err(err)
        }

        /// Stores a photo; returns its ID.
        pub fn put_photo(
            &mut self,
            item_id: &str,
            variant: &str,
            bytes: &[u8],
        ) -> JsResult<String> {
            self.replica.put_photo(item_id, variant, bytes).map_err(err)
        }

        /// Stores a photo under a given ID (cutouts are named after their original).
        pub fn put_photo_with_id(
            &mut self,
            id: &str,
            item_id: &str,
            variant: &str,
            bytes: &[u8],
        ) -> JsResult<()> {
            self.replica
                .put_photo_with_id(id, item_id, variant, bytes)
                .map_err(err)
        }

        /// Every stored photo as JSON `[[id, item, variant], ...]`.
        pub fn all_photos(&self) -> JsResult<String> {
            to_json(&self.replica.all_photos().map_err(err)?)
        }

        /// A photo's encrypted bytes, for uploading to the relay.
        pub fn sealed_photo(&self, id: &str) -> JsResult<Vec<u8>> {
            self.replica.sealed_photo(id).map_err(err)
        }

        /// Stores an encrypted photo downloaded from the relay (checked by decrypting it).
        pub fn put_sealed_photo(
            &mut self,
            id: &str,
            item_id: &str,
            variant: &str,
            sealed: &[u8],
        ) -> JsResult<()> {
            self.replica
                .put_sealed_photo(id, item_id, variant, sealed)
                .map_err(err)
        }

        /// Reads a photo.
        pub fn photo(&self, id: &str) -> JsResult<Vec<u8>> {
            self.replica.photo(id).map_err(err)
        }

        /// Photos of an item as JSON `[[id, variant], ...]`.
        pub fn photos_of(&self, item_id: &str) -> JsResult<String> {
            to_json(&self.replica.photos_of(item_id).map_err(err)?)
        }

        /// An encrypted backup of the whole closet. With a passphrase it also opens with that.
        pub fn backup(&self, pass: Option<String>) -> JsResult<Vec<u8>> {
            let slot = pass
                .as_deref()
                .map(|p| SlotKey::Passphrase(p, KdfParams::recommended()));
            self.replica.backup(slot).map_err(err)
        }

        fn snapshot_from(&self, bytes: &[u8], pass: Option<&str>) -> JsResult<backup::Snapshot> {
            if bytes.starts_with(backup::MAGIC) {
                let mut last = String::from("this backup can't be opened");
                if let Some(p) = pass {
                    match backup::open(bytes, Unlock::Passphrase(p)) {
                        Ok((s, _)) => return Ok(s),
                        Err(e) => last = e.to_string(),
                    }
                }
                for k in self.replica.backup_keys() {
                    if let Ok((s, _)) = backup::open(bytes, Unlock::Key(&k)) {
                        return Ok(s);
                    }
                }
                return Err(last);
            }
            // A 0.1.0 JSON v0 export: merge every account it holds into this closet.
            let accounts = fq_core::import::v0::parse(bytes).map_err(err)?;
            let mut merged = backup::Snapshot::default();
            for a in accounts {
                merged.items.extend(a.snapshot.items);
                merged.outfits.extend(a.snapshot.outfits);
                merged.wear.extend(a.snapshot.wear);
                merged.photos.extend(a.snapshot.photos);
                merged.profile = merged.profile.or(a.snapshot.profile);
                merged.preferences = merged.preferences.or(a.snapshot.preferences);
            }
            Ok(merged)
        }

        /// Previews (or with `apply`, performs) a merge restore from an FQB1 backup or a 0.1.0
        /// JSON v0 export. Returns the report as JSON.
        pub fn restore_from(
            &mut self,
            bytes: &[u8],
            pass: Option<String>,
            apply: bool,
        ) -> JsResult<String> {
            let snap = self.snapshot_from(bytes, pass.as_deref())?;
            let r = self.replica.merge_snapshot(&snap, apply).map_err(err)?;
            to_json(&serde_json::json!({
                "items": r.items, "outfits": r.outfits, "wear": r.wear, "photos": r.photos,
                "profile": r.profile, "preferences": r.preferences, "identical": r.identical,
                "conflicts": r.conflicts.len(),
            }))
        }

        /// This device's sync identity as JSON: device ID, collection, fingerprint, public key.
        pub fn identity(&self) -> JsResult<String> {
            let p = self.replica.public_identity();
            to_json(&serde_json::json!({
                "device": self.replica.device_id(),
                "collection": self.replica.collection(),
                "fingerprint": p.fingerprint(),
                "public": p.to_bytes(),
            }))
        }

        /// Signs a relay sign-in challenge.
        pub fn sign_relay_auth(&self, nonce: &str) -> JsResult<Vec<u8>> {
            self.replica.sign_relay_auth(nonce).map_err(err)
        }

        /// A signed, encrypted batch of this device's unsent ops, with their IDs, as JSON
        /// `{ "ids": [...], "batch": [bytes] }`, or `null` when there's nothing to send.
        pub fn outbox_batch(&self) -> JsResult<String> {
            let ops = self.replica.outbox().map_err(err)?;
            if ops.is_empty() {
                return Ok("null".into());
            }
            let ids: Vec<String> = ops.iter().map(|o| o.id.clone()).collect();
            to_json(
                &serde_json::json!({ "ids": ids, "batch": self.replica.seal_batch(&ops).map_err(err)? }),
            )
        }

        /// Marks ops as sent.
        pub fn mark_sent(&mut self, ids_json: &str) -> JsResult<()> {
            let ids: Vec<String> = serde_json::from_str(ids_json).map_err(err)?;
            self.replica.mark_sent(&ids).map_err(err)
        }

        /// Takes in a message from the relay (`batch` or `keys`) sent by device `sender`.
        pub fn receive(&mut self, kind: &str, sender: &str, bytes: &[u8]) -> JsResult<String> {
            match kind {
                "batch" => match self.replica.receive_batch(sender, bytes) {
                    Ok(r) => to_json(
                        &serde_json::json!({ "applied": r.applied, "duplicates": r.duplicates, "held": r.quarantined }),
                    ),
                    Err(e) => to_json(&serde_json::json!({ "held": 1, "reason": e.to_string() })),
                },
                "keys" => to_json(
                    &serde_json::json!({ "accepted": self.replica.receive_key_update(sender, bytes).map_err(err)? }),
                ),
                _ => Err(format!("unknown message kind {kind}")),
            }
        }

        /// Messages waiting for the relay (key updates, share packages) as JSON.
        pub fn outgoing(&self) -> JsResult<String> {
            let list: Vec<Value> = self
                .replica
                .outgoing()
                .map_err(err)?
                .into_iter()
                .map(|m| serde_json::json!({ "id": m.id, "kind": m.kind, "body": m.body }))
                .collect();
            to_json(&list)
        }

        /// Marks outgoing messages as sent.
        pub fn mark_outgoing_sent(&mut self, ids_json: &str) -> JsResult<()> {
            let ids: Vec<String> = serde_json::from_str(ids_json).map_err(err)?;
            self.replica.mark_messages_sent(&ids).map_err(err)
        }

        /// Paired devices as JSON.
        pub fn devices(&self) -> JsResult<String> {
            let list: Vec<Value> = self
                .replica
                .devices()
                .map_err(err)?
                .into_iter()
                .map(|d| serde_json::json!({ "id": d.id, "name": d.name, "fingerprint": d.public.fingerprint(), "revoked": d.revoked }))
                .collect();
            to_json(&list)
        }

        /// Invites a device (its public identity bytes); returns the invitation bytes.
        pub fn invite(&mut self, public: &[u8], name: &str) -> JsResult<Vec<u8>> {
            let p = fq_core::crypto::identity::PublicIdentity::from_bytes(public).map_err(err)?;
            self.replica.invite(&p, name).map_err(err)
        }

        /// Creates a read-only share. `scope_json` is `{"type":"everything"}` or
        /// `{"type":"selected","items":[...],"outfits":[...]}`; `friends_json` lists base64 public
        /// identities (sharing codes) of the friend's devices. Returns the share ID.
        pub fn create_share(
            &mut self,
            name: &str,
            scope_json: &str,
            friends_json: &str,
        ) -> JsResult<String> {
            use base64::Engine as _;
            let scope: fq_core::store::ShareScope =
                serde_json::from_str(scope_json).map_err(err)?;
            let codes: Vec<String> = serde_json::from_str(friends_json).map_err(err)?;
            let mut friends = Vec::new();
            for c in codes {
                let raw = base64::engine::general_purpose::STANDARD
                    .decode(c.trim())
                    .map_err(|_| "That sharing code isn't valid.".to_string())?;
                friends.push(
                    fq_core::crypto::identity::PublicIdentity::from_bytes(&raw)
                        .map_err(|_| "That sharing code isn't valid.".to_string())?,
                );
            }
            self.replica
                .create_share(name, scope, &friends)
                .map_err(err)
        }

        /// Shares this closet gives, as JSON.
        pub fn shares(&self) -> JsResult<String> {
            let list: Vec<Value> = self
                .replica
                .shares()
                .map_err(err)?
                .into_iter()
                .map(|s| serde_json::json!({
                    "id": s.id, "name": s.name, "scope": s.scope, "revoked": s.revoked,
                    "friends": s.friend_devices.iter().map(|p| serde_json::json!({ "device": fq_core::sync::batch::device_id(p), "fingerprint": p.fingerprint() })).collect::<Vec<_>>(),
                }))
                .collect();
            to_json(&list)
        }

        /// Queues a fresh package for a share.
        pub fn publish_share(&mut self, id: &str) -> JsResult<()> {
            self.replica.publish_share(id).map_err(err)
        }

        /// Revokes a share.
        pub fn revoke_share(&mut self, id: &str) -> JsResult<()> {
            self.replica.revoke_share(id).map_err(err)
        }

        /// Accepts a share invitation from the owner's device (public identity bytes).
        pub fn accept_share(&mut self, owner_public: &[u8], invitation: &[u8]) -> JsResult<String> {
            let p =
                fq_core::crypto::identity::PublicIdentity::from_bytes(owner_public).map_err(err)?;
            self.replica.accept_share(&p, invitation).map_err(err)
        }

        /// Shares received from friends, as JSON.
        pub fn shared_with_me(&self) -> JsResult<String> {
            let list: Vec<Value> = self
                .replica
                .shared_with_me()
                .map_err(err)?
                .into_iter()
                .map(|s| serde_json::json!({ "id": s.id, "name": s.name, "sequence": s.sequence }))
                .collect();
            to_json(&list)
        }

        /// Takes in a share package; returns item and outfit counts as JSON.
        pub fn receive_share_package(&mut self, bytes: &[u8]) -> JsResult<String> {
            let s = self.replica.receive_share_package(bytes).map_err(err)?;
            to_json(&serde_json::json!({ "items": s.items.len(), "outfits": s.outfits.len() }))
        }

        /// Takes in a revocation; returns whether a share was removed.
        pub fn receive_share_revocation(&mut self, bytes: &[u8]) -> JsResult<bool> {
            self.replica.receive_share_revocation(bytes).map_err(err)
        }

        /// The latest copy of a received share (items, outfits, photo list) as JSON.
        pub fn shared_snapshot(&self, id: &str) -> JsResult<String> {
            match self.replica.shared_snapshot(id).map_err(err)? {
                None => Ok("null".into()),
                Some(s) => to_json(&serde_json::json!({
                    "items": s.items,
                    "outfits": s.outfits,
                    "photos": s.photos.iter().map(|p| serde_json::json!({ "id": p.id, "itemId": p.item_id, "variant": p.variant })).collect::<Vec<_>>(),
                })),
            }
        }

        /// A photo from a received share.
        pub fn shared_photo(&self, share_id: &str, photo_id: &str) -> JsResult<Vec<u8>> {
            let s = self
                .replica
                .shared_snapshot(share_id)
                .map_err(err)?
                .ok_or("That share is gone.")?;
            s.photos
                .into_iter()
                .find(|p| p.id == photo_id)
                .map(|p| p.bytes)
                .ok_or_else(|| "That photo isn't in the share.".to_string())
        }

        /// Removes a device and rotates the closet key.
        pub fn revoke_device(&mut self, id: &str) -> JsResult<()> {
            self.replica.revoke_device(id).map_err(err)
        }
    }

    /// What a dispatched call returns.
    #[derive(Debug, PartialEq)]
    pub enum Reply {
        /// JSON or plain text.
        Text(String),
        /// Bytes.
        Bytes(Vec<u8>),
        /// A yes/no answer.
        Bool(bool),
        /// Nothing.
        Null,
    }

    impl Closet {
        /// Calls a method by name with up to three string arguments and some bytes. The web
        /// worker and the native apps both go through here, so they offer the same calls.
        pub fn dispatch(
            &mut self,
            method: &str,
            a: Option<String>,
            b: Option<String>,
            c: Option<String>,
            bytes: Option<Vec<u8>>,
        ) -> JsResult<Reply> {
            let s = |v: JsResult<String>| v.map(Reply::Text);
            let u = |v: JsResult<()>| v.map(|_| Reply::Null);
            let bin = |v: JsResult<Vec<u8>>| v.map(Reply::Bytes);
            let a_ = a.clone().unwrap_or_default();
            let b_ = b.clone().unwrap_or_default();
            let c_ = c.clone().unwrap_or_default();
            let by = bytes.unwrap_or_default();
            let x = self;
            match method {
                "items" => s(x.items()),
                "putItem" => s(x.put_item(&a_)),
                "outfits" => s(x.outfits()),
                "putOutfit" => s(x.put_outfit(&a_)),
                "wear" => s(x.wear()),
                "putWear" => u(x.put_wear(&a_)),
                "profile" => s(x.profile()),
                "putProfile" => u(x.put_profile(&a_)),
                "preferences" => s(x.preferences()),
                "putPreferences" => s(x.put_preferences(&a_)),
                "generate" => s(x.generate(&a_, &b_)),
                "delete" => u(x.delete(&a_, &b_)),
                "restore" => u(x.restore(&a_, &b_)),
                "conflicts" => s(x.conflicts()),
                "setField" => u(String::from_utf8(by)
                    .map_err(|_| "not UTF-8".to_string())
                    .and_then(|v| x.set_field(&a_, &b_, &c_, &v))),
                "putPhoto" => s(x.put_photo(&a_, &b_, &by)),
                "photo" => bin(x.photo(&a_)),
                "putPhotoWithId" => u(x.put_photo_with_id(&a_, &b_, &c_, &by)),
                "allPhotos" => s(x.all_photos()),
                "sealedPhoto" => bin(x.sealed_photo(&a_)),
                "putSealedPhoto" => u(serde_json::from_str::<Vec<String>>(&a_)
                    .map_err(|e| e.to_string())
                    .and_then(|v| {
                        if v.len() != 3 {
                            return Err("expected [id, item, variant]".to_string());
                        }
                        x.put_sealed_photo(&v[0], &v[1], &v[2], &by)
                    })),
                "photosOf" => s(x.photos_of(&a_)),
                "backup" => bin(x.backup(a)),
                "restoreFrom" => s(x.restore_from(&by, a, b_ == "apply")),
                "identity" => s(x.identity()),
                "signRelayAuth" => bin(x.sign_relay_auth(&a_)),
                "outboxBatch" => s(x.outbox_batch()),
                "markSent" => u(x.mark_sent(&a_)),
                "receive" => s(x.receive(&a_, &b_, &by)),
                "outgoing" => s(x.outgoing()),
                "markOutgoingSent" => u(x.mark_outgoing_sent(&a_)),
                "devices" => s(x.devices()),
                "invite" => bin(x.invite(&by, &a_)),
                "revokeDevice" => u(x.revoke_device(&a_)),
                "createShare" => s(x.create_share(&a_, &b_, &c_)),
                "shares" => s(x.shares()),
                "publishShare" => u(x.publish_share(&a_)),
                "revokeShare" => u(x.revoke_share(&a_)),
                "acceptShareWith" => {
                    use base64::Engine as _;
                    let owner = base64::engine::general_purpose::STANDARD
                        .decode(a_.trim())
                        .map_err(|_| "That sharing code isn't valid.".to_string())?;
                    s(x.accept_share(&owner, &by))
                }
                "sharedWithMe" => s(x.shared_with_me()),
                "receiveSharePackage" => s(x.receive_share_package(&by)),
                "receiveShareRevocation" => x.receive_share_revocation(&by).map(Reply::Bool),
                "sharedSnapshot" => s(x.shared_snapshot(&a_)),
                "sharedPhoto" => bin(x.shared_photo(&a_, &b_)),
                other => Err(format!("unknown method {other}")),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod bindings {
    use super::api;
    use wasm_bindgen::prelude::*;

    fn js(e: String) -> JsValue {
        JsValue::from_str(&e)
    }

    /// Installs the OPFS storage backend. Call once in the worker before opening a closet.
    #[wasm_bindgen(js_name = initStorage)]
    pub async fn init_storage() -> Result<(), JsValue> {
        use sqlite_wasm_vfs::sahpool::{OpfsSAHPoolCfg, install};
        install::<sqlite_wasm_rs::WasmOsCallback>(&OpfsSAHPoolCfg::default(), false)
            .await
            .map(|_| ())
            .map_err(|e| JsValue::from_str(&format!("This browser can't store the closet: {e}")))
    }

    /// The core's version.
    #[wasm_bindgen]
    pub fn version() -> String {
        fq_core::VERSION.into()
    }

    /// A new random master key.
    #[wasm_bindgen(js_name = newMaster)]
    pub fn new_master() -> Result<Vec<u8>, JsValue> {
        api::new_master().map_err(js)
    }

    /// Locks a master key with a passphrase.
    #[wasm_bindgen(js_name = wrapMaster)]
    pub fn wrap_master(master: &[u8], pass: &str) -> Result<Vec<u8>, JsValue> {
        api::wrap_master(master, pass).map_err(js)
    }

    /// Unlocks a master key.
    #[wasm_bindgen(js_name = unwrapMaster)]
    pub fn unwrap_master(sealed: &[u8], pass: &str) -> Result<Vec<u8>, JsValue> {
        api::unwrap_master(sealed, pass).map_err(js)
    }

    /// Passphrase strength.
    #[wasm_bindgen]
    pub fn strength(pass: &str) -> Result<String, JsValue> {
        api::strength(pass).map_err(js)
    }

    /// Taxonomy.
    #[wasm_bindgen]
    pub fn taxonomy() -> Result<String, JsValue> {
        api::taxonomy().map_err(js)
    }

    /// Palette of RGBA pixels.
    #[wasm_bindgen]
    pub fn palette(rgba: &[u8], width: u32, height: u32) -> Result<String, JsValue> {
        api::palette(rgba, width, height).map_err(js)
    }

    /// A device identity for pairing (JSON with sealed bytes, public key, fingerprint).
    #[wasm_bindgen(js_name = pendingIdentity)]
    pub fn pending_identity(master: &[u8]) -> Result<String, JsValue> {
        api::pending_identity(master).map_err(js)
    }

    /// Signs a relay challenge with a pending identity.
    #[wasm_bindgen(js_name = signPending)]
    pub fn sign_pending(master: &[u8], sealed: &[u8], nonce: &str) -> Result<Vec<u8>, JsValue> {
        api::sign_pending(master, sealed, nonce).map_err(js)
    }

    /// An open closet.
    #[wasm_bindgen]
    pub struct Closet(api::Closet);

    #[wasm_bindgen]
    impl Closet {
        /// Creates a closet.
        pub fn create(name: &str, master: &[u8], device_name: &str) -> Result<Closet, JsValue> {
            api::Closet::create(name, master, device_name)
                .map(Closet)
                .map_err(js)
        }
        /// Joins a closet from an invitation.
        pub fn join(
            name: &str,
            master: &[u8],
            sealed_identity: &[u8],
            inviter_public: &[u8],
            invitation: &[u8],
        ) -> Result<Closet, JsValue> {
            api::Closet::join(name, master, sealed_identity, inviter_public, invitation)
                .map(Closet)
                .map_err(js)
        }
        /// Opens a closet.
        pub fn open(name: &str, master: &[u8]) -> Result<Closet, JsValue> {
            api::Closet::open(name, master).map(Closet).map_err(js)
        }
        /// Dispatches a call by name with JSON/bytes arguments (see [`api::Closet::dispatch`]).
        pub fn call(
            &mut self,
            method: &str,
            a: Option<String>,
            b: Option<String>,
            c: Option<String>,
            bytes: Option<Vec<u8>>,
        ) -> Result<JsValue, JsValue> {
            Ok(match self.0.dispatch(method, a, b, c, bytes).map_err(js)? {
                api::Reply::Text(x) => JsValue::from_str(&x),
                api::Reply::Bytes(x) => js_sys::Uint8Array::from(x.as_slice()).into(),
                api::Reply::Bool(x) => JsValue::from_bool(x),
                api::Reply::Null => JsValue::NULL,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::api::*;

    #[test]
    fn a_closet_works_through_the_json_api() {
        let dir = tempfile_dir();
        let master = new_master().unwrap();
        let mut c = Closet::create(dir.to_str().unwrap(), &master, "browser").unwrap();
        let item = c.put_item(r#"{"id":"7d3f1b0a-9c55-4a51-9f0e-5c2a1d7b8e11","name":"Shirt","categoryId":"tops"}"#).unwrap();
        assert!(item.contains("\"name\":\"Shirt\""));
        assert!(c.items().unwrap().contains("Shirt"));
        let r = c.generate(r#"{"pieces":1,"layers":{"top":1,"bottom":0,"footwear":0},"includeCosmetics":false}"#, "2026-12-03").unwrap();
        assert!(r.contains("\"status\":\"complete\""), "{r}");
        let err = c
            .generate(r#"{"pieces":1,"lockedItemIds":["x","x"]}"#, "2026-12-03")
            .unwrap_err();
        assert!(err.starts_with("generation-error-duplicate-lock|"));
        let backup = c.backup(None).unwrap();
        let report = c.restore_from(&backup, None, false).unwrap();
        assert!(report.contains("\"identical\":1"), "{report}");
        drop(c);
        assert!(
            Closet::open(dir.to_str().unwrap(), &new_master().unwrap()).is_err(),
            "wrong key"
        );
        let c = Closet::open(dir.to_str().unwrap(), &master).unwrap();
        assert!(c.items().unwrap().contains("Shirt"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_second_device_joins_with_a_pending_identity() {
        let (d1, d2) = (tempfile_dir(), tempfile_dir());
        let (m1, m2) = (new_master().unwrap(), new_master().unwrap());
        let mut a = Closet::create(d1.to_str().unwrap(), &m1, "laptop").unwrap();
        a.put_item(r#"{"id":"7d3f1b0a-9c55-4a51-9f0e-5c2a1d7b8e11","name":"Coat"}"#)
            .unwrap();
        let pending: serde_json::Value =
            serde_json::from_str(&pending_identity(&m2).unwrap()).unwrap();
        let bytes =
            |v: &serde_json::Value| -> Vec<u8> { serde_json::from_value(v.clone()).unwrap() };
        assert!(sign_pending(&m2, &bytes(&pending["sealed"]), "nonce").is_ok());
        let invitation = a.invite(&bytes(&pending["public"]), "phone").unwrap();
        let inviter: serde_json::Value = serde_json::from_str(&a.identity().unwrap()).unwrap();
        let mut b = Closet::join(
            d2.to_str().unwrap(),
            &m2,
            &bytes(&pending["sealed"]),
            &bytes(&inviter["public"]),
            &invitation,
        )
        .unwrap();
        let batch: serde_json::Value = serde_json::from_str(&a.outbox_batch().unwrap()).unwrap();
        let r = b
            .receive(
                "batch",
                inviter["device"].as_str().unwrap(),
                &bytes(&batch["batch"]),
            )
            .unwrap();
        assert!(r.contains("\"applied\""), "{r}");
        assert!(b.items().unwrap().contains("Coat"));
        let _ = (std::fs::remove_dir_all(d1), std::fs::remove_dir_all(d2));
    }

    #[test]
    fn friends_share_through_the_json_api() {
        use base64::Engine as _;
        let (d1, d2) = (tempfile_dir(), tempfile_dir());
        let mut me = Closet::create(d1.to_str().unwrap(), &new_master().unwrap(), "me").unwrap();
        let mut friend =
            Closet::create(d2.to_str().unwrap(), &new_master().unwrap(), "friend").unwrap();
        me.put_item(r#"{"id":"7d3f1b0a-9c55-4a51-9f0e-5c2a1d7b8e11","name":"Coat"}"#)
            .unwrap();
        let bytes =
            |v: &serde_json::Value| -> Vec<u8> { serde_json::from_value(v.clone()).unwrap() };
        let fid: serde_json::Value = serde_json::from_str(&friend.identity().unwrap()).unwrap();
        let code = base64::engine::general_purpose::STANDARD.encode(bytes(&fid["public"]));
        let id = me
            .create_share(
                "For you",
                r#"{"type":"everything"}"#,
                &serde_json::to_string(&[code]).unwrap(),
            )
            .unwrap();
        assert!(me.shares().unwrap().contains("For you"));
        let out: serde_json::Value = serde_json::from_str(&me.outgoing().unwrap()).unwrap();
        let find = |p: &str| {
            out.as_array()
                .unwrap()
                .iter()
                .find(|m| m["kind"].as_str().unwrap().starts_with(p))
                .unwrap()
                .clone()
        };
        let invite = find("share-key:");
        assert_eq!(
            invite["kind"],
            format!("share-key:{}", fid["device"].as_str().unwrap())
        );
        let mid: serde_json::Value = serde_json::from_str(&me.identity().unwrap()).unwrap();
        assert_eq!(
            friend
                .accept_share(&bytes(&mid["public"]), &bytes(&invite["body"]))
                .unwrap(),
            id
        );
        let r = friend
            .receive_share_package(&bytes(&find("share:")["body"]))
            .unwrap();
        assert!(r.contains("\"items\":1"));
        assert!(friend.shared_snapshot(&id).unwrap().contains("Coat"));
        assert!(
            me.create_share("x", r#"{"type":"everything"}"#, r#"["not a code"]"#)
                .is_err()
        );
        let _ = (std::fs::remove_dir_all(d1), std::fs::remove_dir_all(d2));
    }

    #[test]
    fn master_keys_lock_with_a_passphrase() {
        let m = new_master().unwrap();
        // Real parameters (256 MiB); one round trip.
        let sealed = wrap_master(&m, "long browser passphrase").unwrap();
        assert_eq!(
            unwrap_master(&sealed, "long browser passphrase").unwrap(),
            m
        );
        assert!(unwrap_master(&sealed, "wrong").is_err());
    }

    /// web/src/taxonomy.json is the core's taxonomy. Regenerate with
    /// `FQ_WRITE_TAXONOMY=1 cargo test -p fq-wasm taxonomy_file`.
    #[test]
    fn taxonomy_file_matches_the_core() {
        let want: serde_json::Value = serde_json::from_str(&taxonomy().unwrap()).unwrap();
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/taxonomy.json");
        if std::env::var("FQ_WRITE_TAXONOMY").is_ok() {
            std::fs::write(&path, serde_json::to_string_pretty(&want).unwrap() + "\n").unwrap();
        }
        let have: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            have, want,
            "web/src/taxonomy.json is out of date; see this test's comment"
        );
    }

    #[test]
    fn helpers() {
        assert!(taxonomy().unwrap().contains("\"onepiece\""));
        assert!(
            strength("password1")
                .unwrap()
                .contains("\"acceptable\":false")
        );
        let px = vec![255u8; 10 * 10 * 4];
        assert!(palette(&px, 10, 10).unwrap().contains("#ffffff"));
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("fq-wasm-test-{}", fq_core::domain::new_id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
