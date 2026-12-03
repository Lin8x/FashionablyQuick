//! Sync batches: how ops travel between devices through the relay server.
//!
//! ```text
//! "FQS1" | u16 BE signature length | hybrid signature | envelope
//! envelope = XChaCha20-Poly1305 under the collection key, context "sync batch v1|<collection>"
//! plaintext = zstd(JSON array of ops)
//! ```
//!
//! The signature covers the collection ID and the whole envelope, so the server (which sees
//! only ciphertext) can't forge, alter or move batches between collections, and receivers know
//! which paired device sent each one. Ops inside must all carry the sender's device ID.

use super::Op;
use crate::crypto::identity::{DeviceIdentity, HybridSignature, PublicIdentity};
use crate::crypto::keys::KeyRing;
use crate::crypto::{CryptoError, SecretKey, envelope};

/// Magic for a sync batch.
pub const MAGIC: &[u8; 4] = b"FQS1";
/// Most ops in one batch.
pub const MAX_OPS: usize = 5_000;
/// Largest decompressed batch accepted (bounds zstd bombs).
pub const MAX_PLAINTEXT: usize = 32 * 1024 * 1024;

/// Why a batch was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    /// Signature, decryption or format problem.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// Not valid content.
    #[error("invalid sync batch: {0}")]
    Invalid(&'static str),
}

fn context(collection: &str) -> Vec<u8> {
    format!("fashionablyquick sync batch v1|{collection}").into_bytes()
}

/// The device ID ops carry: the first 8 bytes of the device's fingerprint, as hex.
pub fn device_id(public: &PublicIdentity) -> String {
    public.fingerprint().replace(' ', "")[..16].to_owned()
}

/// Packs ops into a signed, encrypted batch.
pub fn seal(
    collection: &str,
    key: &SecretKey,
    sender: &DeviceIdentity,
    ops: &[Op],
) -> Result<Vec<u8>, BatchError> {
    if ops.len() > MAX_OPS {
        return Err(BatchError::Invalid("too many ops"));
    }
    let json = serde_json::to_vec(ops).map_err(|_| BatchError::Invalid("encoding"))?;
    let compressed =
        zstd::bulk::compress(&json, 3).map_err(|_| BatchError::Invalid("compression"))?;
    let body = envelope::seal(key, &context(collection), &compressed)?;
    let signed = [&context(collection)[..], &body].concat();
    let sig = sender.sign("sync-batch", &signed)?.to_bytes();
    let len = u16::try_from(sig.len()).map_err(|_| BatchError::Invalid("signature size"))?;
    Ok([&MAGIC[..], &len.to_be_bytes(), &sig, &body].concat())
}

/// Checks the signature against `sender`, decrypts and decodes the ops.
pub fn open(
    collection: &str,
    key: &SecretKey,
    sender: &PublicIdentity,
    bytes: &[u8],
) -> Result<Vec<Op>, BatchError> {
    open_with(collection, &KeyRing::new(key.clone()), sender, bytes)
}

/// [`open`] with whichever key of the ring the batch was sealed with.
pub fn open_with(
    collection: &str,
    ring: &KeyRing,
    sender: &PublicIdentity,
    bytes: &[u8],
) -> Result<Vec<Op>, BatchError> {
    if bytes.len() < 6 || &bytes[..4] != MAGIC {
        return Err(BatchError::Invalid("not a sync batch"));
    }
    let n = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if bytes.len() < 6 + n {
        return Err(BatchError::Invalid("truncated"));
    }
    let sig = HybridSignature::from_bytes(&bytes[6..6 + n])?;
    let body = &bytes[6 + n..];
    sender.verify(
        "sync-batch",
        &[&context(collection)[..], body].concat(),
        &sig,
    )?;
    let compressed = envelope::open(ring.for_envelope(body)?, &context(collection), body)?;
    let json = zstd::bulk::decompress(&compressed, MAX_PLAINTEXT)
        .map_err(|_| BatchError::Invalid("decompression"))?;
    let ops: Vec<Op> =
        serde_json::from_slice(&json).map_err(|_| BatchError::Invalid("decoding"))?;
    if ops.len() > MAX_OPS {
        return Err(BatchError::Invalid("too many ops"));
    }
    let id = device_id(sender);
    for op in &ops {
        op.check().map_err(BatchError::Invalid)?;
        if op.hlc.node != id {
            return Err(BatchError::Invalid(
                "an op claims to come from another device",
            ));
        }
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::{Change, Hlc, new_op_id};

    fn op(node: &str) -> Op {
        Op {
            id: new_op_id(),
            hlc: Hlc {
                wall_ms: 1,
                counter: 0,
                node: node.into(),
            },
            kind: "item".into(),
            record: "r1".into(),
            change: Change::Delete,
        }
    }

    #[test]
    fn round_trip_and_compression() {
        let me = DeviceIdentity::generate().unwrap();
        let key = SecretKey::generate().unwrap();
        let id = device_id(&me.public());
        let ops: Vec<Op> = (0..500).map(|_| op(&id)).collect();
        let b = seal("c1", &key, &me, &ops).unwrap();
        assert!(
            b.len() < serde_json::to_vec(&ops).unwrap().len(),
            "zstd should shrink repetitive ops"
        );
        assert_eq!(open("c1", &key, &me.public(), &b).unwrap(), ops);
    }

    #[test]
    fn wrong_sender_collection_key_or_tamper_is_refused() {
        let me = DeviceIdentity::generate().unwrap();
        let key = SecretKey::generate().unwrap();
        let b = seal("c1", &key, &me, &[op(&device_id(&me.public()))]).unwrap();
        let other = DeviceIdentity::generate().unwrap();
        assert!(open("c1", &key, &other.public(), &b).is_err());
        assert!(open("c2", &key, &me.public(), &b).is_err());
        assert!(open("c1", &SecretKey::generate().unwrap(), &me.public(), &b).is_err());
        for i in (0..b.len()).step_by(53) {
            let mut t = b.clone();
            t[i] ^= 4;
            assert!(open("c1", &key, &me.public(), &t).is_err(), "byte {i}");
        }
    }

    #[test]
    fn ops_must_carry_the_senders_device_id() {
        let me = DeviceIdentity::generate().unwrap();
        let key = SecretKey::generate().unwrap();
        let b = seal("c1", &key, &me, &[op("ffffffffffffffff")]).unwrap();
        assert_eq!(
            open("c1", &key, &me.public(), &b),
            Err(BatchError::Invalid(
                "an op claims to come from another device"
            ))
        );
    }
}
