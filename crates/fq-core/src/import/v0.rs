//! JSON v0 exports from 0.1.0 (`"format": "fashionablyquick-portable", "version": 0`).

use super::{AccountImport, ImportError, MAX_MEDIA, MAX_RECORDS, Raw, convert};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;

/// Largest export accepted after decompression.
pub const MAX_JSON: u64 = 1536 * 1024 * 1024;

/// Reads a JSON v0 export, plain or gzipped. Strict: any invalid record, photo or reference
/// stops the import, as 0.1.0's own restore did.
pub fn parse(bytes: &[u8]) -> Result<Vec<AccountImport>, ImportError> {
    let json = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .take(MAX_JSON + 1)
            .read_to_end(&mut out)
            .map_err(|_| ImportError::Format("damaged gzip data"))?;
        if out.len() as u64 > MAX_JSON {
            return Err(ImportError::Format("too large"));
        }
        out
    } else {
        bytes.to_vec()
    };
    let v: Value = serde_json::from_slice(&json).map_err(|_| ImportError::Format("not JSON"))?;
    if v.get("format").and_then(Value::as_str) != Some("fashionablyquick-portable") {
        return Err(ImportError::Format("unknown format"));
    }
    if v.get("version").and_then(Value::as_u64) != Some(0) {
        return Err(ImportError::Format("unsupported version"));
    }
    let records = v
        .get("records")
        .and_then(Value::as_object)
        .ok_or(ImportError::Format("no records"))?;
    let list = |kind: &str| -> Result<Vec<Value>, ImportError> {
        let a = records
            .get(kind)
            .and_then(Value::as_array)
            .ok_or(ImportError::Format("missing record list"))?;
        if a.len() > MAX_RECORDS {
            return Err(ImportError::Format("too many records"));
        }
        Ok(a.clone())
    };
    let raw = Raw {
        items: list("item")?,
        outfits: list("outfit")?,
        profiles: list("profile")?,
        wear: list("wear")?,
    };
    let media = v
        .get("media")
        .and_then(Value::as_object)
        .ok_or(ImportError::Format("no media"))?;
    if media.len() > MAX_MEDIA {
        return Err(ImportError::Format("too many photos"));
    }
    let lookup = |id: &str| -> Option<(Vec<u8>, Option<String>)> {
        let m = media.get(id)?;
        let bytes = B64.decode(m.get("data")?.as_str()?).ok()?;
        Some((
            bytes,
            m.get("sha256").and_then(Value::as_str).map(str::to_owned),
        ))
    };
    // JSON exports have no usernames or saved preferences.
    convert(raw, &lookup, &|_| None, &BTreeMap::new(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn reads_a_real_0_1_0_export_split_by_owner() {
        let accounts = parse(&fixture("v0-export.json")).unwrap();
        assert_eq!(
            accounts.len(),
            2,
            "the admin export held two people's records"
        );
        let mine = accounts
            .iter()
            .find(|a| a.snapshot.items.len() == 4)
            .unwrap();
        let names: Vec<&str> = mine
            .snapshot
            .items
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert!(
            names.contains(&"Linen shirt") && names.contains(&"Red lipstick"),
            "{names:?}"
        );
        let shirt = mine
            .snapshot
            .items
            .iter()
            .find(|i| i.name == "Linen shirt")
            .unwrap();
        assert_eq!(shirt.styles, ["Minimalist", "Classic"]);
        assert_eq!(shirt.photos.len(), 1);
        assert_eq!(mine.snapshot.photos.len(), 1);
        assert!(
            mine.snapshot.photos[0]
                .bytes
                .starts_with(super::super::PNG_MAGIC)
        );
        assert_eq!(mine.snapshot.outfits[0].name, "Weekend");
        assert_eq!(mine.snapshot.wear.len(), 1);
        assert_eq!(
            mine.snapshot.profile.as_ref().unwrap().measurements["waist"],
            81.0
        );
        let friend = accounts
            .iter()
            .find(|a| a.snapshot.items.len() == 1)
            .unwrap();
        assert_eq!(friend.snapshot.items[0].name, "Green scarf");
        assert!(accounts.iter().all(|a| a.skipped.is_empty()));
    }

    #[test]
    fn reads_the_gzipped_collection_download() {
        let accounts = parse(&fixture("v0-collection.json.gz")).unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].snapshot.items.len(), 4);
    }

    #[test]
    fn tampered_photos_and_bad_references_are_refused() {
        let mut v: Value = serde_json::from_slice(&fixture("v0-export.json")).unwrap();
        let id = v["media"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        v["media"][&id]["sha256"] = "00".into();
        assert!(matches!(
            parse(&serde_json::to_vec(&v).unwrap()),
            Err(ImportError::Record { .. })
        ));
        let mut v: Value = serde_json::from_slice(&fixture("v0-export.json")).unwrap();
        v["records"]["outfit"][0]["itemIds"][0] = "11111111-1111-4111-8111-111111111111".into();
        assert!(matches!(
            parse(&serde_json::to_vec(&v).unwrap()),
            Err(ImportError::Record { .. })
        ));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(matches!(parse(b"{}"), Err(ImportError::Format(_))));
        assert!(matches!(parse(b"not json"), Err(ImportError::Format(_))));
        assert!(matches!(
            parse(br#"{"format":"fashionablyquick-portable","version":1}"#),
            Err(ImportError::Format(_))
        ));
        assert!(matches!(
            parse(&[0x1f, 0x8b, 0, 0]),
            Err(ImportError::Format(_))
        ));
    }
}
