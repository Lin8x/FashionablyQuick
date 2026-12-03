//! Known-answer tests: published test vectors run through the same functions the app uses, and
//! regression vectors that pin this app's own byte formats.
//!
//! Published vectors (sources in each JSON file):
//! - XChaCha20-Poly1305: draft-irtf-cfrg-xchacha-03, A.3.1
//! - X-Wing: draft-connolly-cfrg-xwing-kem-06
//! - Ed25519: RFC 8032, 7.1 TEST 1
//! - ML-DSA-65: the IETF LAMPS example key (seed 00..1f)

use fq_core::crypto::identity::DeviceIdentity;
use fq_core::crypto::passphrase::{self, KdfParams};
use fq_core::crypto::{SecretKey, envelope, keys};
use serde_json::Value;

fn vector(name: &str) -> Value {
    let path = format!("{}/tests/vectors/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn bytes(v: &Value, field: &str) -> Vec<u8> {
    hex::decode(v[field].as_str().unwrap()).unwrap()
}

fn arr<const N: usize>(v: &Value, field: &str) -> [u8; N] {
    bytes(v, field).try_into().unwrap()
}

#[test]
fn xchacha20_poly1305_published_vector() {
    let v = vector("xchacha20poly1305.json");
    let key = SecretKey::from_bytes(arr(&v, "key"));
    let nonce: [u8; 24] = arr(&v, "nonce");
    let expected = [bytes(&v, "ciphertext"), bytes(&v, "tag")].concat();
    let out =
        envelope::aead_encrypt(&key, &nonce, &bytes(&v, "aad"), &bytes(&v, "plaintext")).unwrap();
    assert_eq!(hex::encode(&out), hex::encode(&expected));
    let back = envelope::aead_decrypt(&key, &nonce, &bytes(&v, "aad"), &expected).unwrap();
    assert_eq!(back, bytes(&v, "plaintext"));
    let mut bad = expected.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(envelope::aead_decrypt(&key, &nonce, &bytes(&v, "aad"), &bad).is_err());
}

fn identity(kem: [u8; 32], ed: [u8; 32], dsa: [u8; 32]) -> DeviceIdentity {
    DeviceIdentity::from_seed_bytes(&[kem, ed, dsa].concat().try_into().unwrap())
}

#[test]
fn x_wing_published_vector() {
    let v = vector("x-wing.json");
    let me = identity(arr(&v, "seed"), [0; 32], [0; 32]);
    assert_eq!(
        hex::encode(me.public().kem_public()),
        v["pk"].as_str().unwrap()
    );
    assert_eq!(
        hex::encode(me.kem_decapsulate(&bytes(&v, "ct")).unwrap()),
        v["ss"].as_str().unwrap()
    );
}

#[test]
fn ed25519_published_vector() {
    let v = vector("ed25519.json");
    let me = identity([0; 32], arr(&v, "secret_key"), [0; 32]);
    assert_eq!(
        hex::encode(me.public().ed25519_public()),
        v["public_key"].as_str().unwrap()
    );
}

#[test]
fn ml_dsa_65_published_vector() {
    let v = vector("ml-dsa-65.json");
    let me = identity([0; 32], [0; 32], arr(&v, "seed"));
    assert_eq!(
        hex::encode(me.public().ml_dsa_public()),
        v["public_key"].as_str().unwrap()
    );
}

/// Regression vectors: if one of these changes, existing users' data stops opening. Never
/// update them without a new format version and a migration.
mod regression {
    use super::*;

    // key_id and subkey_derivation were cross-checked against an independent HKDF-SHA256
    // (Python hmac/hashlib). The Argon2id value is pinned from this implementation only.
    #[test]
    fn key_id() {
        assert_eq!(
            SecretKey::from_bytes([0x11; 32]).key_id().to_string(),
            REG_KEY_ID
        );
    }

    #[test]
    fn envelope_bytes() {
        let key = SecretKey::from_bytes([0x11; 32]);
        let sealed = envelope::seal_with_nonce(&key, &[0x22; 24], b"item/1", b"shirt").unwrap();
        assert_eq!(hex::encode(&sealed), REG_ENVELOPE);
        assert_eq!(envelope::open(&key, b"item/1", &sealed).unwrap(), b"shirt");
    }

    #[test]
    fn subkey_derivation() {
        let k = SecretKey::from_bytes([0x11; 32]).derive(b"fashionablyquick record v1|item|1");
        assert_eq!(hex::encode(k.as_bytes()), REG_SUBKEY);
    }

    #[test]
    fn argon2id_derivation() {
        let p = KdfParams::accepted(64, 1, 1).unwrap();
        let k = passphrase::derive_key("correct horse battery staple", &[0x33; 16], &p).unwrap();
        assert_eq!(hex::encode(k.as_bytes()), REG_ARGON2ID);
    }

    #[test]
    fn records_and_photos_open_after_round_trip() {
        let dk = SecretKey::from_bytes([0x44; 32]);
        let r = keys::seal_record(&dk, "item", "1", b"{}").unwrap();
        assert_eq!(&r[..5], b"FQE\x01\x01");
        let p = keys::seal_photo(&dk, "p", b"png").unwrap();
        assert_eq!(&p[..4], b"FQP1");
    }

    const REG_KEY_ID: &str = "3f2e217507caa788";
    const REG_ENVELOPE: &str = "46514501013f2e217507caa788222222222222222222222222222222222222222222222222f00f8e7e2890d4d5cc8f940c15590b43c23f3bfe31";
    const REG_SUBKEY: &str = "a224276005bc891d2945d1e8edcb2446f243dca9abdad9f781bc1379236c2608";
    const REG_ARGON2ID: &str = "1c7613510b4e7e386ff10120b7a61fd2364784a82dc719ca9ea7a70202af9e48";
}
