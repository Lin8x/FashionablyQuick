//! Sync: an operation log with hybrid logical clocks and field-level last-writer-wins.
//!
//! Every change, local or remote, is an [`Op`] with a unique ID and an [`Hlc`] timestamp. Ops are
//! applied idempotently (a repeated ID is ignored) and commutatively: the state of a record is a
//! function of the set of ops, whatever order they arrive in, so all devices converge.
//!
//! - **Fields** take the value of the write with the highest timestamp. Each write records the
//!   timestamp of the value it replaced (`base`). A losing write is a *conflict* when the winner
//!   didn't build on it (`loser.hlc > winner.base`), meaning the two were made concurrently. The
//!   conflict inbox lists these; resolving one is just another write based on the winner.
//! - **Deletes** are tombstones. A record is deleted when its latest delete is newer than its
//!   latest restore. An edit newer than the delete is listed as a conflict ("edited after it was
//!   deleted"), resolved by restoring or deleting again.
//! - **Clock skew**: ops stamped more than [`hlc::MAX_SKEW_MS`] ahead of this device's clock are
//!   held in quarantine and retried, instead of letting a wrong clock win every conflict.
//!
//! Ops travel between devices in [`batch`]es: zstd-compressed, encrypted with the collection key
//! and signed by the sending device.

pub mod batch;
pub mod hlc;
pub mod relay;

pub use hlc::{Clock, ClockSkew, Hlc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Kinds of synced records.
pub const RECORD_KINDS: &[&str] = &[
    "item",
    "outfit",
    "profile",
    "wear",
    "preferences",
    "device",
    "share",
];

/// One field write.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldWrite {
    /// New value.
    pub value: serde_json::Value,
    /// Timestamp of the value this write replaced, or `None` if the writer saw no value.
    pub base: Option<Hlc>,
}

/// What an op does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Change {
    /// Sets fields (creating the record if needed).
    Put {
        /// Field name to write.
        fields: BTreeMap<String, FieldWrite>,
    },
    /// Deletes the record (a tombstone; field history is kept so it can be restored).
    Delete,
    /// Undoes earlier deletes.
    Restore,
}

/// A change to one record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    /// Unique op ID (UUID v7).
    pub id: String,
    /// When, and on which device.
    pub hlc: Hlc,
    /// Record kind, one of [`RECORD_KINDS`].
    pub kind: String,
    /// Record ID.
    pub record: String,
    /// The change.
    pub change: Change,
}

impl Op {
    /// Checks shape: known kind, a UUID op ID, sane record ID and field names.
    pub fn check(&self) -> Result<(), &'static str> {
        if uuid::Uuid::parse_str(&self.id).is_err() {
            return Err("op ID");
        }
        if !RECORD_KINDS.contains(&self.kind.as_str()) {
            return Err("record kind");
        }
        if self.record.is_empty() || self.record.len() > 64 {
            return Err("record ID");
        }
        if self.hlc.node.len() != 16 {
            return Err("device ID");
        }
        if let Change::Put { fields } = &self.change {
            if fields.is_empty() || fields.len() > 64 {
                return Err("field count");
            }
            if fields
                .keys()
                .any(|k| k.is_empty() || k.len() > 64 || k == "id")
            {
                return Err("field name");
            }
        }
        Ok(())
    }
}

/// The conflict rule: a write that lost is a conflict when the winner wasn't based on it or on
/// anything newer.
pub fn is_conflict(loser: &Hlc, winner_base: Option<&Hlc>) -> bool {
    match winner_base {
        None => true,
        Some(base) => loser > base,
    }
}

/// A new op ID.
pub fn new_op_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(wall: u64, node: &str) -> Hlc {
        Hlc {
            wall_ms: wall,
            counter: 0,
            node: node.into(),
        }
    }

    #[test]
    fn conflict_rule() {
        // The winner saw the loser's value (or something newer): not a conflict.
        assert!(!is_conflict(&ts(5, "a"), Some(&ts(5, "a"))));
        assert!(!is_conflict(&ts(5, "a"), Some(&ts(6, "b"))));
        // The winner was based on something older: concurrent edits.
        assert!(is_conflict(&ts(5, "a"), Some(&ts(4, "b"))));
        assert!(is_conflict(&ts(5, "a"), None));
    }

    #[test]
    fn op_shape_checks() {
        let good = Op {
            id: new_op_id(),
            hlc: ts(1, "0123456789abcdef"),
            kind: "item".into(),
            record: "r".into(),
            change: Change::Put {
                fields: [(
                    "name".to_string(),
                    FieldWrite {
                        value: "Shirt".into(),
                        base: None,
                    },
                )]
                .into(),
            },
        };
        assert!(good.check().is_ok());
        let mut bad = good.clone();
        bad.kind = "account".into();
        assert!(bad.check().is_err());
        let mut bad = good.clone();
        bad.change = Change::Put {
            fields: [(
                "id".to_string(),
                FieldWrite {
                    value: "x".into(),
                    base: None,
                },
            )]
            .into(),
        };
        assert!(
            bad.check().is_err(),
            "the record ID is not a writable field"
        );
        let json = serde_json::to_string(&good).unwrap();
        assert_eq!(serde_json::from_str::<Op>(&json).unwrap(), good);
    }
}
