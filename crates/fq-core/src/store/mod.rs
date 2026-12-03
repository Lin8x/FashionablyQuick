//! A device's local, encrypted copy of a closet (a *replica*).
//!
//! Layout of a replica directory:
//!
//! ```text
//! closet.db          SQLite: op log, field versions, materialized records (values encrypted)
//! media/<id>.fqp     encrypted photos
//! ```
//!
//! Every change goes through the op log, local or remote, so a device's state is always the
//! result of applying its set of ops (see [`crate::sync`]). Record values, op bodies and photos
//! are encrypted with the collection's data key, which is stored wrapped by the master key.
//! Table structure, record kinds and IDs, timestamps and field names are not encrypted.

mod merge;
mod migrations;
mod rotation;
mod shares;
pub use merge::MergeReport;
pub use migrations::{MigrationError, latest as schema_version};
pub use rotation::Outgoing;
pub use shares::{ReceivedShare, Share, ShareScope};

use crate::crypto::identity::{DeviceIdentity, PublicIdentity, seal_to};
use crate::crypto::keys::KeyRing;
use crate::crypto::{CryptoError, SecretKey, keys};
use crate::domain::{Item, Outfit, Profile, ValidationErrors, WearEvent};
use crate::sync::batch::{self, BatchError, device_id};
use crate::sync::{Change, Clock, FieldWrite, Hlc, Op, is_conflict, new_op_id};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Milliseconds since the Unix epoch.
pub type TimeSource = Arc<dyn Fn() -> u64 + Send + Sync>;

fn system_time() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Problems with a replica.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite failed.
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    /// Schema version problem.
    #[error(transparent)]
    Migration(#[from] MigrationError),
    /// Decryption failed: wrong master key, or the file was changed.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// A sync batch was refused.
    #[error(transparent)]
    Batch(#[from] BatchError),
    /// A record failed validation.
    #[error(transparent)]
    Invalid(#[from] ValidationErrors),
    /// Filesystem problem.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// The directory has no replica, or already has one.
    #[error("{0}")]
    Setup(&'static str),
    /// A batch came from a device this replica doesn't know (yet), or one that was removed.
    #[error("unknown or removed device {0}")]
    UnknownDevice(String),
    /// Stored data isn't in the expected shape.
    #[error("damaged closet data: {0}")]
    Damaged(&'static str),
    /// No such record.
    #[error("not found")]
    NotFound,
}

/// What happened to a received batch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReceiveReport {
    /// Ops applied.
    pub applied: usize,
    /// Ops already known (repeated delivery).
    pub duplicates: usize,
    /// Ops held back because the sender's clock is too far ahead.
    pub quarantined: usize,
}

/// A conflict waiting for the person to look at it.
#[derive(Debug, Clone, PartialEq)]
pub enum Conflict {
    /// Two devices changed the same field without seeing each other's change. `current` won by
    /// timestamp; `other` is the value that lost.
    Field {
        /// Record kind.
        kind: String,
        /// Record ID.
        record: String,
        /// Field name.
        field: String,
        /// The value in use now.
        current: Value,
        /// The concurrent value that lost.
        other: Value,
        /// Device that made the losing change.
        other_device: String,
    },
    /// The record was changed after it was deleted.
    EditedAfterDelete {
        /// Record kind.
        kind: String,
        /// Record ID.
        record: String,
        /// Device that made the edit.
        device: String,
    },
}

/// A paired device.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// Device ID (16 hex digits).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Public keys.
    pub public: PublicIdentity,
    /// Removed from the closet; its batches are refused.
    pub revoked: bool,
}

/// A materialized record: ID, winning field values, deleted flag.
type Materialized = (String, Map<String, Value>, bool);

struct Version {
    hlc: Hlc,
    base: Option<Hlc>,
    value: Value,
}

/// A device's encrypted closet.
pub struct Replica {
    conn: Connection,
    dir: PathBuf,
    collection: String,
    keys: KeyRing,
    master: SecretKey,
    identity: DeviceIdentity,
    device: String,
    clock: Clock,
    time: TimeSource,
}

const DB: &str = "closet.db";

/// The SQLite VFS used in the browser: SQLite's OPFS "sync access handle pool", installed by the
/// web app before any replica is opened.
#[cfg(target_arch = "wasm32")]
pub const BROWSER_VFS: &str = "opfs-sahpool";

#[cfg(not(target_arch = "wasm32"))]
fn open_conn(dir: &Path) -> Result<Connection, StoreError> {
    std::fs::create_dir_all(dir.join("media"))?;
    let mut conn = Connection::open(dir.join(DB))?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        let _ = std::fs::set_permissions(dir.join(DB), std::fs::Permissions::from_mode(0o600));
    }
    migrations::migrate(&mut conn)?;
    Ok(conn)
}

/// In the browser, `dir` names the replica inside the origin's private file system (OPFS).
#[cfg(target_arch = "wasm32")]
fn open_conn(dir: &Path) -> Result<Connection, StoreError> {
    use rusqlite::OpenFlags;
    let path = format!("/{}/{DB}", dir.display());
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut conn = Connection::open_with_flags_and_vfs(path, flags, BROWSER_VFS)?;
    // The pool VFS has no shared-memory WAL; rollback journal it is.
    conn.execute_batch(
        "PRAGMA journal_mode=DELETE; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;",
    )?;
    migrations::migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(not(target_arch = "wasm32"))]
fn db_exists(dir: &Path) -> bool {
    dir.join(DB).exists()
}

#[cfg(target_arch = "wasm32")]
fn db_exists(dir: &Path) -> bool {
    use rusqlite::OpenFlags;
    Connection::open_with_flags_and_vfs(
        format!("/{}/{DB}", dir.display()),
        OpenFlags::SQLITE_OPEN_READ_WRITE,
        BROWSER_VFS,
    )
    .is_ok()
}

fn meta_get(conn: &Connection, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()?)
}

fn meta_set(conn: &Connection, key: &str, value: &[u8]) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO meta(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn text(v: Option<Vec<u8>>, what: &'static str) -> Result<String, StoreError> {
    String::from_utf8(v.ok_or(StoreError::Damaged(what))?).map_err(|_| StoreError::Damaged(what))
}

/// The invitation a paired device hands a new one.
#[derive(serde::Serialize, serde::Deserialize)]
struct Invitation {
    collection: String,
    /// Every key generation (epoch, base64 key), so the new device can read all history.
    keys: Vec<(u32, String)>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredKey {
    epoch: u32,
    wrapped: String,
}

/// Saves every key generation, each wrapped under the master key.
fn save_keys(
    conn: &Connection,
    master: &SecretKey,
    collection: &str,
    ring: &KeyRing,
) -> Result<(), StoreError> {
    let mut list = Vec::new();
    for (epoch, k) in ring.all() {
        list.push(StoredKey {
            epoch,
            wrapped: B64.encode(keys::wrap(master, &format!("collection/{collection}"), k)?),
        });
    }
    meta_set(
        conn,
        "keys",
        &serde_json::to_vec(&list).map_err(|_| StoreError::Damaged("keys"))?,
    )
}

/// Loads every key generation. Replicas made before key rotation existed have a single
/// `data_key` entry, read as epoch 0.
fn load_keys(
    conn: &Connection,
    master: &SecretKey,
    collection: &str,
) -> Result<KeyRing, StoreError> {
    let purpose = format!("collection/{collection}");
    if let Some(b) = meta_get(conn, "keys")? {
        let list: Vec<StoredKey> =
            serde_json::from_slice(&b).map_err(|_| StoreError::Damaged("keys"))?;
        let mut ring = KeyRing::default();
        for k in list {
            let raw = B64
                .decode(&k.wrapped)
                .map_err(|_| StoreError::Damaged("keys"))?;
            ring.add(k.epoch, keys::unwrap(master, &purpose, &raw)?);
        }
        if ring.all().next().is_none() {
            return Err(StoreError::Damaged("keys"));
        }
        return Ok(ring);
    }
    let wrapped = meta_get(conn, "data_key")?.ok_or(StoreError::Damaged("data key"))?;
    Ok(KeyRing::new(keys::unwrap(master, &purpose, &wrapped)?))
}

impl Replica {
    /// Creates a new, empty closet in `dir` with this device as its first device.
    pub fn create(dir: &Path, master: &SecretKey, device_name: &str) -> Result<Self, StoreError> {
        Self::create_with(
            dir,
            master,
            device_name,
            uuid::Uuid::new_v4().to_string(),
            SecretKey::generate()?,
            None,
        )
    }

    fn create_with(
        dir: &Path,
        master: &SecretKey,
        device_name: &str,
        collection: String,
        data_key: SecretKey,
        time: Option<TimeSource>,
    ) -> Result<Self, StoreError> {
        let conn = open_conn(dir)?;
        if meta_get(&conn, "collection")?.is_some() {
            return Err(StoreError::Setup("this folder already holds a closet"));
        }
        let identity = DeviceIdentity::generate()?;
        meta_set(&conn, "collection", collection.as_bytes())?;
        meta_set(&conn, "identity", &identity.seal(master)?)?;
        let keys = KeyRing::new(data_key);
        save_keys(&conn, master, &collection, &keys)?;
        let device = device_id(&identity.public());
        let mut r = Replica {
            conn,
            dir: dir.to_owned(),
            collection,
            keys,
            master: master.clone(),
            clock: Clock::new(&device, None),
            identity,
            device,
            time: time.unwrap_or_else(|| Arc::new(system_time)),
        };
        let public = r.identity.public();
        r.register_device(&public, device_name)?;
        Ok(r)
    }

    /// Opens an existing closet. Fails with a crypto error if `master` is the wrong key.
    pub fn open(dir: &Path, master: &SecretKey) -> Result<Self, StoreError> {
        if !db_exists(dir) {
            return Err(StoreError::Setup("no closet in this folder"));
        }
        let conn = open_conn(dir)?;
        let collection = text(meta_get(&conn, "collection")?, "collection")?;
        let identity = DeviceIdentity::open(
            master,
            &meta_get(&conn, "identity")?.ok_or(StoreError::Damaged("identity"))?,
        )?;
        let keys = load_keys(&conn, master, &collection)?;
        let device = device_id(&identity.public());
        let last = meta_get(&conn, "clock")?
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|s| s.parse().ok());
        Ok(Replica {
            conn,
            dir: dir.to_owned(),
            collection,
            keys,
            master: master.clone(),
            clock: Clock::new(&device, last),
            identity,
            device,
            time: Arc::new(system_time),
        })
    }

    /// Uses another clock (tests, simulations).
    pub fn set_time_source(&mut self, time: TimeSource) {
        self.time = time;
    }

    /// This closet's collection ID.
    pub fn collection(&self) -> &str {
        &self.collection
    }

    /// This device's ID.
    pub fn device_id(&self) -> &str {
        &self.device
    }

    /// This device's public keys, to show as a QR code or fingerprint when pairing.
    pub fn public_identity(&self) -> PublicIdentity {
        self.identity.public()
    }

    /// Signs a relay server's sign-in challenge (see [`crate::sync::relay`]).
    pub fn sign_relay_auth(&self, nonce: &str) -> Result<Vec<u8>, StoreError> {
        Ok(self
            .identity
            .sign(
                crate::sync::relay::AUTH_CONTEXT,
                &crate::sync::relay::auth_message(nonce),
            )?
            .to_bytes())
    }

    /// The directory holding this replica.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    // ------------------------------------------------------------------ pairing

    fn register_device(
        &mut self,
        public: &PublicIdentity,
        name: &str,
    ) -> Result<String, StoreError> {
        let id = device_id(public);
        let mut fields = Map::new();
        fields.insert(
            "public".into(),
            Value::String(B64.encode(public.to_bytes())),
        );
        fields.insert(
            "name".into(),
            Value::String(name.chars().take(80).collect()),
        );
        fields.insert("revoked".into(), Value::Bool(false));
        self.put_fields("device", &id, fields)?;
        Ok(id)
    }

    /// Adds a new device to this closet and returns its invitation: the collection key sealed to
    /// the new device and signed by this one. Compare fingerprints on both screens first.
    pub fn invite(
        &mut self,
        new_device: &PublicIdentity,
        name: &str,
    ) -> Result<Vec<u8>, StoreError> {
        self.register_device(new_device, name)?;
        let inv = Invitation {
            collection: self.collection.clone(),
            keys: self
                .keys
                .all()
                .map(|(e, k)| (e, B64.encode(k.as_bytes())))
                .collect(),
        };
        let plain = zeroize::Zeroizing::new(
            serde_json::to_vec(&inv).map_err(|_| StoreError::Damaged("invite"))?,
        );
        let sealed = seal_to(new_device, "device-invite", &plain)?;
        let sig = self.identity.sign("device-invite", &sealed)?.to_bytes();
        Ok([&(sig.len() as u32).to_be_bytes()[..], &sig, &sealed].concat())
    }

    /// Joins a closet with an invitation from `inviter` (whose fingerprint the person checked).
    /// `identity` must be the identity whose public keys were given to the inviter. After
    /// joining, receive the inviter's batches to get the closet's contents.
    pub fn join(
        dir: &Path,
        master: &SecretKey,
        identity: DeviceIdentity,
        inviter: &PublicIdentity,
        invitation: &[u8],
    ) -> Result<Self, StoreError> {
        if invitation.len() < 4 {
            return Err(StoreError::Damaged("invitation"));
        }
        let n = u32::from_be_bytes(invitation[..4].try_into().expect("4 bytes")) as usize;
        if invitation.len() < 4 + n {
            return Err(StoreError::Damaged("invitation"));
        }
        let sig = crate::crypto::identity::HybridSignature::from_bytes(&invitation[4..4 + n])?;
        let sealed = &invitation[4 + n..];
        inviter.verify("device-invite", sealed, &sig)?;
        let plain = zeroize::Zeroizing::new(identity.open_from("device-invite", sealed)?);
        let inv: Invitation =
            serde_json::from_slice(&plain).map_err(|_| StoreError::Damaged("invitation"))?;
        let mut keys = KeyRing::default();
        for (epoch, b64) in &inv.keys {
            let raw = zeroize::Zeroizing::new(
                B64.decode(b64)
                    .map_err(|_| StoreError::Damaged("invitation"))?,
            );
            let key: [u8; 32] = raw
                .as_slice()
                .try_into()
                .map_err(|_| StoreError::Damaged("invitation"))?;
            keys.add(*epoch, SecretKey::from_bytes(key));
        }
        if keys.all().next().is_none() {
            return Err(StoreError::Damaged("invitation"));
        }

        let conn = open_conn(dir)?;
        if meta_get(&conn, "collection")?.is_some() {
            return Err(StoreError::Setup("this folder already holds a closet"));
        }
        meta_set(&conn, "collection", inv.collection.as_bytes())?;
        meta_set(&conn, "identity", &identity.seal(master)?)?;
        save_keys(&conn, master, &inv.collection, &keys)?;
        let device = device_id(&identity.public());
        let r = Replica {
            conn,
            dir: dir.to_owned(),
            collection: inv.collection,
            keys,
            master: master.clone(),
            clock: Clock::new(&device, None),
            identity,
            device,
            time: Arc::new(system_time),
        };
        // Trust the inviter's key (checked by the person) until its device record arrives by
        // sync. This device's own record was written by the inviter and arrives the same way.
        meta_set(&r.conn, "inviter", &inviter.to_bytes())?;
        Ok(r)
    }

    /// Paired devices, from the synced device records.
    pub fn devices(&self) -> Result<Vec<Device>, StoreError> {
        let mut out = Vec::new();
        for (id, obj, deleted) in self.materialized("device")? {
            if deleted {
                continue;
            }
            let Some(public) = obj
                .get("public")
                .and_then(Value::as_str)
                .and_then(|s| B64.decode(s).ok())
            else {
                continue;
            };
            let Ok(public) = PublicIdentity::from_bytes(&public) else {
                continue;
            };
            if device_id(&public) != id {
                continue; // a record whose key doesn't match its ID is ignored
            }
            out.push(Device {
                id,
                name: obj
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                public,
                revoked: obj.get("revoked").and_then(Value::as_bool).unwrap_or(false),
            });
        }
        Ok(out)
    }

    /// Removes a device: its future batches are refused everywhere once this syncs, and the
    /// collection key is rotated so it can't read anything written afterwards. Send the queued
    /// key update ([`Replica::outgoing`]) along with the next batch.
    pub fn revoke_device(&mut self, id: &str) -> Result<(), StoreError> {
        if id == self.device {
            return Err(StoreError::Setup("a device can't remove itself"));
        }
        let mut fields = Map::new();
        fields.insert("revoked".into(), Value::Bool(true));
        self.put_fields("device", id, fields)?;
        self.rotate_key()
    }

    // ------------------------------------------------------------------ local writes

    fn now(&self) -> u64 {
        (self.time)()
    }

    /// Writes changed fields of a record as one op. Returns the op ID, or `None` if nothing changed.
    fn put_fields(
        &mut self,
        kind: &str,
        id: &str,
        fields: Map<String, Value>,
    ) -> Result<Option<String>, StoreError> {
        let current = self.field_winners(kind, id)?;
        let mut writes = BTreeMap::new();
        for (k, v) in fields {
            if k == "id" {
                continue;
            }
            match current.get(&k) {
                Some((value, _)) if *value == v => {}
                other => {
                    writes.insert(
                        k,
                        FieldWrite {
                            value: v,
                            base: other.map(|(_, h)| h.clone()),
                        },
                    );
                }
            }
        }
        let deleted = self.is_deleted(kind, id)?;
        if writes.is_empty() && !deleted {
            return Ok(None);
        }
        let tx_ops = {
            let mut ops = Vec::new();
            if deleted {
                // Writing to a deleted record (for example re-saving it) restores it.
                ops.push(self.local_op(kind, id, Change::Restore));
            }
            if !writes.is_empty() {
                ops.push(self.local_op(kind, id, Change::Put { fields: writes }));
            }
            ops
        };
        let last = tx_ops.last().map(|o| o.id.clone());
        self.apply_all(&tx_ops, true)?;
        Ok(last)
    }

    fn local_op(&mut self, kind: &str, id: &str, change: Change) -> Op {
        let hlc = self.clock.tick(self.now());
        Op {
            id: new_op_id(),
            hlc,
            kind: kind.into(),
            record: id.into(),
            change,
        }
    }

    fn put_value<T: serde::Serialize>(
        &mut self,
        kind: &str,
        id: &str,
        value: &T,
    ) -> Result<Option<String>, StoreError> {
        let Value::Object(fields) =
            serde_json::to_value(value).map_err(|_| StoreError::Damaged("encode"))?
        else {
            return Err(StoreError::Damaged("encode"));
        };
        self.put_fields(kind, id, fields)
    }

    /// Saves an item (validated). Only changed fields are written.
    pub fn put_item(&mut self, item: &mut Item) -> Result<Option<String>, StoreError> {
        item.normalize_and_validate()?;
        let id = item.id.clone();
        self.put_value("item", &id, item)
    }

    /// Saves an outfit (validated).
    pub fn put_outfit(&mut self, outfit: &mut Outfit) -> Result<Option<String>, StoreError> {
        outfit.normalize_and_validate()?;
        let id = outfit.id.clone();
        self.put_value("outfit", &id, outfit)
    }

    /// Saves the body-measurement profile (one per closet).
    pub fn put_profile(&mut self, profile: &Profile) -> Result<Option<String>, StoreError> {
        profile.validate()?;
        self.put_value("profile", "profile", profile)
    }

    /// Records a day something was worn.
    pub fn put_wear(&mut self, wear: &WearEvent) -> Result<Option<String>, StoreError> {
        wear.validate()?;
        self.put_value("wear", &wear.id.clone(), wear)
    }

    /// Saves generation preferences.
    pub fn put_preferences(
        &mut self,
        prefs: &crate::domain::generate::GenerationRequest,
    ) -> Result<Option<String>, StoreError> {
        prefs.validate()?;
        self.put_value("preferences", "generation", prefs)
    }

    /// Writes one field directly: used to resolve a conflict by choosing a value.
    pub fn set_field(
        &mut self,
        kind: &str,
        id: &str,
        field: &str,
        value: Value,
    ) -> Result<(), StoreError> {
        let mut m = Map::new();
        m.insert(field.into(), value.clone());
        if self.put_fields(kind, id, m.clone())?.is_none() {
            // Same value as now: still write it, based on the winner, to settle the conflict.
            let base = self
                .field_winners(kind, id)?
                .get(field)
                .map(|(_, h)| h.clone());
            let op = self.local_op(
                kind,
                id,
                Change::Put {
                    fields: [(field.to_owned(), FieldWrite { value, base })].into(),
                },
            );
            self.apply_all(&[op], true)?;
        }
        Ok(())
    }

    /// Deletes a record (a tombstone; it can be restored).
    pub fn delete(&mut self, kind: &str, id: &str) -> Result<(), StoreError> {
        let op = self.local_op(kind, id, Change::Delete);
        self.apply_all(&[op], true)
    }

    /// Restores a deleted record with its latest field values.
    pub fn restore(&mut self, kind: &str, id: &str) -> Result<(), StoreError> {
        let op = self.local_op(kind, id, Change::Restore);
        self.apply_all(&[op], true)
    }

    // ------------------------------------------------------------------ applying ops

    fn seal_value(
        &self,
        kind: &str,
        record: &str,
        field: &str,
        op: &str,
        v: &Value,
    ) -> Result<Vec<u8>, StoreError> {
        let json = serde_json::to_vec(v).map_err(|_| StoreError::Damaged("encode"))?;
        Ok(self
            .keys
            .seal_record("field", &format!("{kind}/{record}/{field}/{op}"), &json)?)
    }

    /// Applies ops in one transaction; duplicates are skipped.
    fn apply_all(&mut self, ops: &[Op], local: bool) -> Result<(), StoreError> {
        self.apply_all_counting(ops, local, None).map(|_| ())
    }

    fn apply_all_counting(
        &mut self,
        ops: &[Op],
        local: bool,
        fail_after: Option<usize>,
    ) -> Result<(usize, usize), StoreError> {
        let mut sealed = Vec::with_capacity(ops.len());
        for op in ops {
            let body = serde_json::to_vec(op).map_err(|_| StoreError::Damaged("encode"))?;
            let mut values = Vec::new();
            if let Change::Put { fields } = &op.change {
                for (f, w) in fields {
                    values.push((
                        f.clone(),
                        w.base.clone(),
                        self.seal_value(&op.kind, &op.record, f, &op.id, &w.value)?,
                    ));
                }
            }
            sealed.push((self.keys.seal_record("op", &op.id, &body)?, values));
        }
        let clock = self.clock.last().to_string();
        let tx = self.conn.transaction()?;
        let mut applied = 0;
        let mut duplicates = 0;
        let mut touched = std::collections::BTreeSet::new();
        for (n, (op, (body, values))) in ops.iter().zip(sealed).enumerate() {
            if fail_after == Some(n) {
                return Err(StoreError::Setup("simulated crash"));
            }
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO ops(id,hlc,device,kind,record,body,local) VALUES(?,?,?,?,?,?,?)",
                params![op.id, op.hlc.to_string(), op.hlc.node, op.kind, op.record, body, local],
            )?;
            if inserted == 0 {
                duplicates += 1;
                continue;
            }
            applied += 1;
            match &op.change {
                Change::Put { .. } => {
                    for (field, base, value) in values {
                        tx.execute(
                            "INSERT INTO field_versions(kind,record,field,op_id,hlc,base,value) VALUES(?,?,?,?,?,?,?)",
                            params![op.kind, op.record, field, op.id, op.hlc.to_string(), base.map(|b| b.to_string()), value],
                        )?;
                    }
                }
                Change::Delete | Change::Restore => {
                    let action = if op.change == Change::Delete {
                        "delete"
                    } else {
                        "restore"
                    };
                    tx.execute(
                        "INSERT INTO lifecycle(op_id,kind,record,hlc,action) VALUES(?,?,?,?,?)",
                        params![op.id, op.kind, op.record, op.hlc.to_string(), action],
                    )?;
                }
            }
            touched.insert((op.kind.clone(), op.record.clone()));
        }
        tx.execute(
            "INSERT INTO meta(key,value) VALUES('clock',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [clock.as_bytes()],
        )?;
        for (kind, record) in &touched {
            Self::materialize_in(&tx, &self.keys, kind, record)?;
        }
        tx.commit()?;
        Ok((applied, duplicates))
    }

    fn versions_in(
        conn: &Connection,
        key: &KeyRing,
        kind: &str,
        record: &str,
    ) -> Result<BTreeMap<String, Vec<Version>>, StoreError> {
        let mut stmt = conn.prepare(
            "SELECT field, op_id, hlc, base, value FROM field_versions WHERE kind=? AND record=?",
        )?;
        let rows = stmt.query_map(params![kind, record], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Vec<u8>>(4)?,
            ))
        })?;
        let mut out: BTreeMap<String, Vec<Version>> = BTreeMap::new();
        for row in rows {
            let (field, op, hlc, base, value) = row?;
            let json =
                key.open_record("field", &format!("{kind}/{record}/{field}/{op}"), &value)?;
            out.entry(field).or_default().push(Version {
                hlc: hlc.parse().map_err(|_| StoreError::Damaged("timestamp"))?,
                base: base
                    .map(|b| b.parse())
                    .transpose()
                    .map_err(|_| StoreError::Damaged("timestamp"))?,
                value: serde_json::from_slice(&json)
                    .map_err(|_| StoreError::Damaged("field value"))?,
            });
        }
        for v in out.values_mut() {
            v.sort_by(|a, b| b.hlc.cmp(&a.hlc)); // newest first: the winner is v[0]
        }
        Ok(out)
    }

    fn lifecycle_in(
        conn: &Connection,
        kind: &str,
        record: &str,
    ) -> Result<(Option<Hlc>, Option<Hlc>), StoreError> {
        let get = |action: &str| -> Result<Option<Hlc>, StoreError> {
            let s: Option<String> = conn.query_row(
                "SELECT MAX(hlc) FROM lifecycle WHERE kind=? AND record=? AND action=?",
                params![kind, record, action],
                |r| r.get(0),
            )?;
            s.map(|s| s.parse().map_err(|_| StoreError::Damaged("timestamp")))
                .transpose()
        };
        Ok((get("delete")?, get("restore")?))
    }

    fn deleted_from(lifecycle: &(Option<Hlc>, Option<Hlc>)) -> bool {
        match lifecycle {
            (Some(d), Some(r)) => d > r,
            (Some(_), None) => true,
            _ => false,
        }
    }

    fn materialize_in(
        conn: &Connection,
        key: &KeyRing,
        kind: &str,
        record: &str,
    ) -> Result<(), StoreError> {
        let versions = Self::versions_in(conn, key, kind, record)?;
        let deleted = Self::deleted_from(&Self::lifecycle_in(conn, kind, record)?);
        let mut obj = Map::new();
        for (field, v) in versions {
            obj.insert(field, v[0].value.clone());
        }
        let json =
            serde_json::to_vec(&Value::Object(obj)).map_err(|_| StoreError::Damaged("encode"))?;
        let sealed = key.seal_record(kind, record, &json)?;
        conn.execute(
            "INSERT INTO records(kind,id,deleted,data) VALUES(?,?,?,?) ON CONFLICT(kind,id) DO UPDATE SET deleted=excluded.deleted, data=excluded.data",
            params![kind, record, deleted, sealed],
        )?;
        Ok(())
    }

    fn field_winners(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<BTreeMap<String, (Value, Hlc)>, StoreError> {
        Ok(Self::versions_in(&self.conn, &self.keys, kind, id)?
            .into_iter()
            .map(|(f, mut v)| {
                let w = v.swap_remove(0);
                (f, (w.value, w.hlc))
            })
            .collect())
    }

    fn is_deleted(&self, kind: &str, id: &str) -> Result<bool, StoreError> {
        Ok(Self::deleted_from(&Self::lifecycle_in(
            &self.conn, kind, id,
        )?))
    }

    // ------------------------------------------------------------------ reading

    fn materialized(&self, kind: &str) -> Result<Vec<Materialized>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, deleted, data FROM records WHERE kind=? ORDER BY id")?;
        let rows = stmt.query_map([kind], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, deleted, data) = row?;
            let json = self.keys.open_record(kind, &id, &data)?;
            let Value::Object(obj) =
                serde_json::from_slice(&json).map_err(|_| StoreError::Damaged("record"))?
            else {
                return Err(StoreError::Damaged("record"));
            };
            out.push((id, obj, deleted));
        }
        Ok(out)
    }

    fn typed<T: serde::de::DeserializeOwned>(&self, kind: &str) -> Result<Vec<T>, StoreError> {
        let mut out = Vec::new();
        for (id, mut obj, deleted) in self.materialized(kind)? {
            if deleted {
                continue;
            }
            obj.insert("id".into(), Value::String(id));
            // A record whose fields don't form a valid value (for example from a newer app) is
            // skipped here and kept in the log untouched.
            if let Ok(v) = serde_json::from_value(Value::Object(obj)) {
                out.push(v);
            }
        }
        Ok(out)
    }

    /// Items that aren't deleted.
    pub fn items(&self) -> Result<Vec<Item>, StoreError> {
        self.typed("item")
    }

    /// One item, if it exists and isn't deleted.
    pub fn item(&self, id: &str) -> Result<Option<Item>, StoreError> {
        Ok(self.items()?.into_iter().find(|i| i.id == id))
    }

    /// Outfits that aren't deleted.
    pub fn outfits(&self) -> Result<Vec<Outfit>, StoreError> {
        self.typed("outfit")
    }

    /// Wear history.
    pub fn wear_events(&self) -> Result<Vec<WearEvent>, StoreError> {
        self.typed("wear")
    }

    /// The profile, or the default if none was saved.
    pub fn profile(&self) -> Result<Profile, StoreError> {
        Ok(self
            .typed::<Profile>("profile")?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    /// Saved generation preferences, or the defaults.
    pub fn preferences(&self) -> Result<crate::domain::generate::GenerationRequest, StoreError> {
        Ok(self
            .typed("preferences")?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    /// IDs of deleted records of a kind (for an undo or trash view).
    pub fn deleted_ids(&self, kind: &str) -> Result<Vec<String>, StoreError> {
        Ok(self
            .materialized(kind)?
            .into_iter()
            .filter(|(_, _, d)| *d)
            .map(|(id, _, _)| id)
            .collect())
    }

    /// The conflict inbox.
    pub fn conflicts(&self) -> Result<Vec<Conflict>, StoreError> {
        let mut out = Vec::new();
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT kind, record FROM field_versions ORDER BY kind, record")?;
        let records: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (kind, record) in records {
            let versions = Self::versions_in(&self.conn, &self.keys, &kind, &record)?;
            let life = Self::lifecycle_in(&self.conn, &kind, &record)?;
            if Self::deleted_from(&life) {
                let deleted_at = life.0.clone().expect("deleted implies a delete");
                if let Some(v) = versions
                    .values()
                    .flatten()
                    .filter(|v| v.hlc > deleted_at)
                    .max_by(|a, b| a.hlc.cmp(&b.hlc))
                {
                    out.push(Conflict::EditedAfterDelete {
                        kind: kind.clone(),
                        record: record.clone(),
                        device: v.hlc.node.clone(),
                    });
                }
                continue;
            }
            for (field, v) in versions {
                let winner = &v[0];
                for loser in &v[1..] {
                    if loser.value != winner.value && is_conflict(&loser.hlc, winner.base.as_ref())
                    {
                        out.push(Conflict::Field {
                            kind: kind.clone(),
                            record: record.clone(),
                            field: field.clone(),
                            current: winner.value.clone(),
                            other: loser.value.clone(),
                            other_device: loser.hlc.node.clone(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------------ sync

    /// Local ops not yet sent, oldest first.
    pub fn outbox(&self) -> Result<Vec<Op>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, body FROM ops WHERE local=1 AND sent=0 ORDER BY hlc")?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, body) = row?;
            let json = self.keys.open_record("op", &id, &body)?;
            out.push(serde_json::from_slice(&json).map_err(|_| StoreError::Damaged("op"))?);
        }
        Ok(out)
    }

    /// Every op this replica has (local and received), oldest first. Used to bring a newly
    /// paired device up to date.
    pub fn all_ops(&self) -> Result<Vec<Op>, StoreError> {
        let mut stmt = self.conn.prepare("SELECT id, body FROM ops ORDER BY hlc")?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, body) = row?;
            let json = self.keys.open_record("op", &id, &body)?;
            out.push(serde_json::from_slice(&json).map_err(|_| StoreError::Damaged("op"))?);
        }
        Ok(out)
    }

    /// Ops this device made (the only ones it may send: batches are signed per device).
    pub fn local_ops(&self) -> Result<Vec<Op>, StoreError> {
        Ok(self
            .all_ops()?
            .into_iter()
            .filter(|o| o.hlc.node == self.device)
            .collect())
    }

    /// Packs ops into a signed, encrypted batch for the relay.
    pub fn seal_batch(&self, ops: &[Op]) -> Result<Vec<u8>, StoreError> {
        Ok(batch::seal(
            &self.collection,
            self.keys.current(),
            &self.identity,
            ops,
        )?)
    }

    /// Marks ops as delivered to the relay.
    pub fn mark_sent(&mut self, ids: &[String]) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute("UPDATE ops SET sent=1 WHERE id=?", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    fn device_public(&self, id: &str) -> Result<Option<PublicIdentity>, StoreError> {
        let devices = self.devices()?;
        if let Some(d) = devices.iter().find(|d| d.id == id) {
            return Ok((!d.revoked).then(|| d.public.clone()));
        }
        // Before the first sync, a joining device knows only the device that invited it.
        if let Some(b) = meta_get(&self.conn, "inviter")? {
            let p = PublicIdentity::from_bytes(&b)?;
            if device_id(&p) == id {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    /// Receives a batch from paired device `sender`. A batch from a device this replica doesn't
    /// know yet is kept and retried after later batches (which may introduce that device).
    pub fn receive_batch(
        &mut self,
        sender: &str,
        bytes: &[u8],
    ) -> Result<ReceiveReport, StoreError> {
        self.receive_inner(sender, bytes, None)
    }

    #[cfg(test)]
    fn receive_batch_crashing(
        &mut self,
        sender: &str,
        bytes: &[u8],
        after: usize,
    ) -> Result<ReceiveReport, StoreError> {
        self.receive_inner(sender, bytes, Some(after))
    }

    fn receive_inner(
        &mut self,
        sender: &str,
        bytes: &[u8],
        fail_after: Option<usize>,
    ) -> Result<ReceiveReport, StoreError> {
        let Some(public) = self.device_public(sender)? else {
            if self.devices()?.iter().any(|d| d.id == sender && d.revoked) {
                return Err(StoreError::UnknownDevice(sender.into()));
            }
            self.hold("unknown-device", sender, bytes)?;
            return Err(StoreError::UnknownDevice(sender.into()));
        };
        let ops = match batch::open_with(&self.collection, &self.keys, &public, bytes) {
            Err(BatchError::Crypto(CryptoError::WrongKey)) => {
                // Sealed with a key generation this device hasn't received yet.
                self.hold("unknown-key", sender, bytes)?;
                return Err(StoreError::Crypto(CryptoError::WrongKey));
            }
            other => other?,
        };
        let now = self.now();
        let mut ready = Vec::new();
        let mut report = ReceiveReport::default();
        let mut skewed = Vec::new();
        for op in ops {
            match self.clock.observe(&op.hlc, now) {
                Ok(()) => ready.push(op),
                Err(_) => skewed.push(op),
            }
        }
        if !skewed.is_empty() {
            report.quarantined = skewed.len();
            let held = self.seal_batch_as_held(&skewed)?;
            self.hold("clock-skew", sender, &held)?;
        }
        let (applied, duplicates) = self.apply_all_counting(&ready, false, fail_after)?;
        report.applied = applied;
        report.duplicates = duplicates;
        if applied > 0 {
            self.retry_held()?;
        }
        Ok(report)
    }

    /// Held ops are re-encrypted locally (not the sender's signed batch, since only some of its
    /// ops were held); they were already verified on arrival.
    fn seal_batch_as_held(&self, ops: &[Op]) -> Result<Vec<u8>, StoreError> {
        let json = serde_json::to_vec(ops).map_err(|_| StoreError::Damaged("encode"))?;
        let id = new_op_id();
        Ok([
            id.as_bytes(),
            b"|",
            &self.keys.seal_record("held", &id, &json)?,
        ]
        .concat())
    }

    fn hold(&mut self, reason: &str, sender: &str, body: &[u8]) -> Result<(), StoreError> {
        let id = hex::encode(&sha2_digest(body)[..16]);
        self.conn.execute(
            "INSERT OR IGNORE INTO quarantine(id,sender,body,reason,received_ms) VALUES(?,?,?,?,?)",
            params![id, sender, body, reason, self.now() as i64],
        )?;
        Ok(())
    }

    /// Items held back: (reason, sending device, count of entries).
    pub fn held(&self) -> Result<Vec<(String, String)>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT reason, sender FROM quarantine ORDER BY received_ms")?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }

    /// Retries held batches and ops (after time passes or new devices arrive). Returns ops applied.
    pub fn retry_held(&mut self) -> Result<usize, StoreError> {
        let mut total = 0;
        loop {
            let rows: Vec<(String, String, Vec<u8>, String)> = {
                let mut stmt = self.conn.prepare(
                    "SELECT id, sender, body, reason FROM quarantine ORDER BY received_ms",
                )?;
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                    .collect::<Result<_, _>>()?
            };
            let mut progressed = false;
            for (qid, sender, body, reason) in rows {
                if reason == "clock-skew" {
                    if let Some(n) = self.retry_skewed(&body)? {
                        self.conn
                            .execute("DELETE FROM quarantine WHERE id=?", [&qid])?;
                        total += n;
                        progressed = true;
                    }
                } else if self.device_public(&sender)?.is_some() {
                    if reason == "unknown-key" && !self.can_open_batch(&body) {
                        continue; // its key hasn't arrived yet
                    }
                    self.conn
                        .execute("DELETE FROM quarantine WHERE id=?", [&qid])?;
                    match self.receive_inner(&sender, &body, None) {
                        Ok(r) => total += r.applied,
                        Err(StoreError::UnknownDevice(_))
                        | Err(StoreError::Crypto(CryptoError::WrongKey)) => {}
                        Err(e) => return Err(e),
                    }
                    progressed = true;
                }
            }
            if !progressed {
                return Ok(total);
            }
        }
    }

    /// Whether this device has the key a held batch was sealed with.
    fn can_open_batch(&self, bytes: &[u8]) -> bool {
        if bytes.len() < 6 {
            return false;
        }
        let n = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
        bytes.len() > 6 + n && self.keys.for_envelope(&bytes[6 + n..]).is_ok()
    }

    /// `Ok(None)` while the ops are still too far in the future.
    fn retry_skewed(&mut self, body: &[u8]) -> Result<Option<usize>, StoreError> {
        let sep = body
            .iter()
            .position(|b| *b == b'|')
            .ok_or(StoreError::Damaged("held ops"))?;
        let id = std::str::from_utf8(&body[..sep]).map_err(|_| StoreError::Damaged("held ops"))?;
        let json = self.keys.open_record("held", id, &body[sep + 1..])?;
        let ops: Vec<Op> =
            serde_json::from_slice(&json).map_err(|_| StoreError::Damaged("held ops"))?;
        let now = self.now();
        if ops
            .iter()
            .any(|op| op.hlc.wall_ms > now + crate::sync::hlc::MAX_SKEW_MS)
        {
            return Ok(None);
        }
        for op in &ops {
            let _ = self.clock.observe(&op.hlc, now);
        }
        Ok(Some(self.apply_all_counting(&ops, false, None)?.0))
    }

    // ------------------------------------------------------------------ photos

    #[cfg(not(target_arch = "wasm32"))]
    fn photo_path(&self, id: &str) -> PathBuf {
        self.dir.join("media").join(format!("{id}.fqp"))
    }

    /// Writes an encrypted photo: a file on devices with a file system, a database row in the
    /// browser.
    fn write_sealed_photo(&self, id: &str, sealed: &[u8]) -> Result<(), StoreError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            write_atomic(&self.photo_path(id), sealed)?;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.conn.execute(
                "INSERT INTO media_blobs(id, data) VALUES(?, ?) ON CONFLICT(id) DO UPDATE SET data = excluded.data",
                params![id, sealed],
            )?;
        }
        Ok(())
    }

    fn read_sealed_photo(&self, id: &str) -> Result<Vec<u8>, StoreError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Ok(std::fs::read(self.photo_path(id))?)
        }
        #[cfg(target_arch = "wasm32")]
        {
            Ok(self
                .conn
                .query_row("SELECT data FROM media_blobs WHERE id = ?", [id], |r| {
                    r.get(0)
                })?)
        }
    }

    /// The encrypted bytes of a photo, as stored (for uploading to the relay).
    pub fn sealed_photo(&self, id: &str) -> Result<Vec<u8>, StoreError> {
        self.read_sealed_photo(id)
    }

    /// Stores an encrypted photo received from the relay. It is checked by decrypting it before
    /// it is kept.
    pub fn put_sealed_photo(
        &mut self,
        id: &str,
        item_id: &str,
        variant: &str,
        sealed: &[u8],
    ) -> Result<(), StoreError> {
        uuid::Uuid::parse_str(id).map_err(|_| StoreError::Setup("photo IDs are UUIDs"))?;
        let plain = self.keys.open_photo(id, sealed)?;
        self.write_sealed_photo(id, sealed)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO photos(id,item_id,variant,sha256,bytes) VALUES(?,?,?,?,?)",
            params![
                id,
                item_id,
                variant,
                hex::encode(sha2_digest(&plain)),
                plain.len() as i64
            ],
        )?;
        Ok(())
    }

    /// Stores a photo for an item, encrypted under its own key. `variant` is `original` or
    /// `cutout`. Returns the photo ID.
    pub fn put_photo(
        &mut self,
        item_id: &str,
        variant: &str,
        bytes: &[u8],
    ) -> Result<String, StoreError> {
        if !matches!(variant, "original" | "cutout") {
            return Err(StoreError::Setup(
                "photo variant must be original or cutout",
            ));
        }
        let id = crate::domain::new_id();
        let sealed = self.keys.seal_photo(&id, bytes)?;
        self.write_sealed_photo(&id, &sealed)?;
        self.conn.execute(
            "INSERT INTO photos(id,item_id,variant,sha256,bytes) VALUES(?,?,?,?,?)",
            params![
                id,
                item_id,
                variant,
                hex::encode(sha2_digest(bytes)),
                bytes.len() as i64
            ],
        )?;
        Ok(id)
    }

    /// Stores a photo under a given ID (imports keep their original IDs).
    pub fn put_photo_with_id(
        &mut self,
        id: &str,
        item_id: &str,
        variant: &str,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        uuid::Uuid::parse_str(id).map_err(|_| StoreError::Setup("photo IDs are UUIDs"))?;
        let sealed = self.keys.seal_photo(id, bytes)?;
        self.write_sealed_photo(id, &sealed)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO photos(id,item_id,variant,sha256,bytes) VALUES(?,?,?,?,?)",
            params![
                id,
                item_id,
                variant,
                hex::encode(sha2_digest(bytes)),
                bytes.len() as i64
            ],
        )?;
        Ok(())
    }

    /// Reads and decrypts a photo, checking it against its recorded hash.
    pub fn photo(&self, id: &str) -> Result<Vec<u8>, StoreError> {
        let want: String = self
            .conn
            .query_row("SELECT sha256 FROM photos WHERE id=?", [id], |r| r.get(0))
            .optional()?
            .ok_or(StoreError::NotFound)?;
        let bytes = self.keys.open_photo(id, &self.read_sealed_photo(id)?)?;
        if hex::encode(sha2_digest(&bytes)) != want {
            return Err(StoreError::Damaged("photo checksum"));
        }
        Ok(bytes)
    }

    /// Every stored photo: (id, item, variant).
    pub fn all_photos(&self) -> Result<Vec<(String, String, String)>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, item_id, variant FROM photos ORDER BY rowid")?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?)
    }

    /// Photo IDs stored for an item: (id, variant).
    pub fn photos_of(&self, item_id: &str) -> Result<Vec<(String, String)>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, variant FROM photos WHERE item_id=? ORDER BY rowid")?;
        Ok(stmt
            .query_map([item_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }
}

fn sha2_digest(b: &[u8]) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(b).to_vec()
}

/// Writes a file so it's either fully there or not at all: temporary file, fsync, rename.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests;
