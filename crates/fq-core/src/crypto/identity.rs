//! Device identities: hybrid key exchange and hybrid signatures.
//!
//! Each device has three seeds, kept wrapped by the master key:
//!
//! - X-Wing (draft-connolly-cfrg-xwing-kem-06: X25519 + ML-KEM-768) to receive keys, for example
//!   a friend's share key or a new device's copy of the data keys. X-Wing's combiner hashes both
//!   shared secrets, so the result stays secret while either X25519 or ML-KEM-768 holds.
//! - Ed25519 and ML-DSA-65 (FIPS 204) to sign. A hybrid signature is valid only when both halves
//!   verify, so forging one needs both schemes broken.
//!
//! The public half ([`PublicIdentity`]) is what other devices and the sync server see.

use super::{CryptoError, SecretKey, envelope, hkdf_expand, os_rng, random_array};
use ed25519_dalek::Signer as _;
use ml_dsa::{Keypair as _, MlDsa65};
use sha2::{Digest, Sha256};
use x_wing::{Decapsulate as _, Decapsulator as _, Encapsulate as _, KeyExport as _};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Domain separation for every signature this app makes.
const SIG_CONTEXT: &[u8] = b"fashionablyquick sig v1";
/// Size of an X-Wing public key.
pub const KEM_PUBLIC_LEN: usize = x_wing::ENCAPSULATION_KEY_SIZE;
/// Size of an X-Wing ciphertext.
pub const KEM_CIPHERTEXT_LEN: usize = x_wing::CIPHERTEXT_SIZE;

/// A device's private keys. Wiped from memory when dropped. Never printed.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DeviceIdentity {
    kem_seed: [u8; 32],
    ed_seed: [u8; 32],
    dsa_seed: [u8; 32],
}

impl std::fmt::Debug for DeviceIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DeviceIdentity({})", self.public().fingerprint())
    }
}

/// A device's public keys.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicIdentity {
    kem: Vec<u8>,
    ed: [u8; 32],
    dsa: Vec<u8>,
}

impl std::fmt::Debug for PublicIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PublicIdentity({})", self.fingerprint())
    }
}

/// An Ed25519 + ML-DSA-65 signature.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HybridSignature {
    ed: [u8; 64],
    dsa: Vec<u8>,
}

fn dsa_key(seed: &[u8; 32]) -> ml_dsa::SigningKey<MlDsa65> {
    ml_dsa::SigningKey::<MlDsa65>::from_seed(&(*seed).into())
}

fn signed_message(context: &str, message: &[u8]) -> Vec<u8> {
    let c = context.as_bytes();
    [
        SIG_CONTEXT,
        b"|",
        &(c.len() as u32).to_be_bytes(),
        c,
        b"|",
        message,
    ]
    .concat()
}

impl DeviceIdentity {
    /// A new random identity.
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(Self {
            kem_seed: random_array()?,
            ed_seed: random_array()?,
            dsa_seed: random_array()?,
        })
    }

    /// The identity from its 96-byte seed (as written by [`DeviceIdentity::to_seed_bytes`]).
    pub fn from_seed_bytes(b: &[u8; 96]) -> Self {
        let mut s = Self {
            kem_seed: [0; 32],
            ed_seed: [0; 32],
            dsa_seed: [0; 32],
        };
        s.kem_seed.copy_from_slice(&b[..32]);
        s.ed_seed.copy_from_slice(&b[32..64]);
        s.dsa_seed.copy_from_slice(&b[64..]);
        s
    }

    /// The 96 seed bytes. Store only encrypted ([`DeviceIdentity::seal`]).
    pub fn to_seed_bytes(&self) -> zeroize::Zeroizing<[u8; 96]> {
        let mut b = zeroize::Zeroizing::new([0u8; 96]);
        b[..32].copy_from_slice(&self.kem_seed);
        b[32..64].copy_from_slice(&self.ed_seed);
        b[64..].copy_from_slice(&self.dsa_seed);
        b
    }

    /// The identity encrypted under the master key, for storage.
    pub fn seal(&self, master: &SecretKey) -> Result<Vec<u8>, CryptoError> {
        envelope::seal(
            master,
            b"fashionablyquick device identity v1",
            &*self.to_seed_bytes(),
        )
    }

    /// Opens [`DeviceIdentity::seal`].
    pub fn open(master: &SecretKey, sealed: &[u8]) -> Result<Self, CryptoError> {
        let raw = zeroize::Zeroizing::new(envelope::open(
            master,
            b"fashionablyquick device identity v1",
            sealed,
        )?);
        let b: [u8; 96] = raw
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::Tampered)?;
        Ok(Self::from_seed_bytes(&b))
    }

    fn kem(&self) -> x_wing::DecapsulationKey {
        x_wing::DecapsulationKey::from(self.kem_seed)
    }

    /// The public keys to give to other devices.
    pub fn public(&self) -> PublicIdentity {
        let ed = ed25519_dalek::SigningKey::from_bytes(&self.ed_seed)
            .verifying_key()
            .to_bytes();
        let dsa = dsa_key(&self.dsa_seed).verifying_key().encode().to_vec();
        PublicIdentity {
            kem: self.kem().encapsulation_key().to_bytes().to_vec(),
            ed,
            dsa,
        }
    }

    /// Signs `message` for `context` (for example `"sync-op"` or `"share-invite"`). A signature
    /// made for one context never verifies for another.
    pub fn sign(&self, context: &str, message: &[u8]) -> Result<HybridSignature, CryptoError> {
        let m = signed_message(context, message);
        let ed = ed25519_dalek::SigningKey::from_bytes(&self.ed_seed)
            .sign(&m)
            .to_bytes();
        let dsa = dsa_key(&self.dsa_seed)
            .expanded_key()
            .sign_randomized(&m, SIG_CONTEXT, &mut os_rng())
            .map_err(|_| CryptoError::Random)?
            .encode()
            .to_vec();
        Ok(HybridSignature { ed, dsa })
    }

    /// X-Wing decapsulation: the 32-byte shared secret for a ciphertext. [`DeviceIdentity::open_from`]
    /// uses this; it is public so known-answer tests can check it directly.
    #[doc(hidden)]
    pub fn kem_decapsulate(&self, ciphertext: &[u8]) -> Result<[u8; 32], CryptoError> {
        let ct = x_wing::Ciphertext::try_from(ciphertext)
            .map_err(|_| CryptoError::Malformed("KEM ciphertext"))?;
        Ok(self.kem().decapsulate(&ct).into())
    }

    /// Decrypts something sent with [`seal_to`] to this device.
    pub fn open_from(&self, context: &str, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if sealed.len() < 4 + KEM_CIPHERTEXT_LEN || &sealed[..4] != SEAL_TO_MAGIC {
            return Err(CryptoError::Malformed("not a message for a device"));
        }
        let ct_bytes = &sealed[4..4 + KEM_CIPHERTEXT_LEN];
        let shared = zeroize::Zeroizing::new(self.kem_decapsulate(ct_bytes)?);
        let key = seal_to_key(&*shared, &self.public(), ct_bytes, context);
        envelope::open(
            &key,
            &seal_to_aad(context, ct_bytes),
            &sealed[4 + KEM_CIPHERTEXT_LEN..],
        )
        .map_err(|e| {
            if e == CryptoError::WrongKey {
                CryptoError::Tampered
            } else {
                e
            }
        })
    }
}

impl PublicIdentity {
    /// Canonical bytes: X-Wing key, Ed25519 key, ML-DSA-65 key, each with a u16 length.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6 + self.kem.len() + 32 + self.dsa.len());
        for part in [&self.kem[..], &self.ed[..], &self.dsa[..]] {
            out.extend_from_slice(&(part.len() as u16).to_be_bytes());
            out.extend_from_slice(part);
        }
        out
    }

    /// Reads [`PublicIdentity::to_bytes`], checking every key parses.
    pub fn from_bytes(b: &[u8]) -> Result<Self, CryptoError> {
        let mut parts = Vec::with_capacity(3);
        let mut rest = b;
        for _ in 0..3 {
            if rest.len() < 2 {
                return Err(CryptoError::Malformed("public identity"));
            }
            let n = u16::from_be_bytes([rest[0], rest[1]]) as usize;
            if rest.len() < 2 + n {
                return Err(CryptoError::Malformed("public identity"));
            }
            parts.push(rest[2..2 + n].to_vec());
            rest = &rest[2 + n..];
        }
        if !rest.is_empty() {
            return Err(CryptoError::Malformed("public identity"));
        }
        let ed: [u8; 32] = parts[1]
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::Malformed("Ed25519 key"))?;
        ed25519_dalek::VerifyingKey::from_bytes(&ed)
            .map_err(|_| CryptoError::Malformed("Ed25519 key"))?;
        x_wing::EncapsulationKey::try_from(parts[0].as_slice())
            .map_err(|_| CryptoError::Malformed("X-Wing key"))?;
        let dsa_enc = ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(parts[2].as_slice())
            .map_err(|_| CryptoError::Malformed("ML-DSA key"))?;
        let _ = ml_dsa::VerifyingKey::<MlDsa65>::decode(&dsa_enc);
        Ok(Self {
            kem: parts.remove(0),
            ed,
            dsa: parts.remove(1),
        })
    }

    /// The X-Wing public key.
    pub fn kem_public(&self) -> &[u8] {
        &self.kem
    }

    /// The Ed25519 public key.
    pub fn ed25519_public(&self) -> &[u8; 32] {
        &self.ed
    }

    /// The ML-DSA-65 public key.
    pub fn ml_dsa_public(&self) -> &[u8] {
        &self.dsa
    }

    /// A short, human-comparable fingerprint: SHA-256 of [`PublicIdentity::to_bytes`], first 16
    /// bytes, as eight groups of four hex digits. Shown when pairing devices or adding friends.
    pub fn fingerprint(&self) -> String {
        let h = Sha256::digest(self.to_bytes());
        h[..16]
            .chunks(2)
            .map(hex::encode)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Checks a signature made by [`DeviceIdentity::sign`] for the same context and message.
    pub fn verify(
        &self,
        context: &str,
        message: &[u8],
        sig: &HybridSignature,
    ) -> Result<(), CryptoError> {
        let m = signed_message(context, message);
        let ed = ed25519_dalek::VerifyingKey::from_bytes(&self.ed)
            .map_err(|_| CryptoError::BadSignature)?;
        ed.verify_strict(&m, &ed25519_dalek::Signature::from_bytes(&sig.ed))
            .map_err(|_| CryptoError::BadSignature)?;
        let enc = ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(self.dsa.as_slice())
            .map_err(|_| CryptoError::BadSignature)?;
        let vk = ml_dsa::VerifyingKey::<MlDsa65>::decode(&enc);
        let s = ml_dsa::Signature::<MlDsa65>::try_from(sig.dsa.as_slice())
            .map_err(|_| CryptoError::BadSignature)?;
        if vk.verify_with_context(&m, SIG_CONTEXT, &s) {
            Ok(())
        } else {
            Err(CryptoError::BadSignature)
        }
    }
}

impl HybridSignature {
    /// 64 bytes of Ed25519 signature, then the ML-DSA-65 signature.
    pub fn to_bytes(&self) -> Vec<u8> {
        [&self.ed[..], &self.dsa[..]].concat()
    }

    /// Reads [`HybridSignature::to_bytes`].
    pub fn from_bytes(b: &[u8]) -> Result<Self, CryptoError> {
        if b.len() <= 64 {
            return Err(CryptoError::Malformed("signature"));
        }
        let mut ed = [0u8; 64];
        ed.copy_from_slice(&b[..64]);
        Ok(Self {
            ed,
            dsa: b[64..].to_vec(),
        })
    }
}

/// Magic for a message sealed to a device.
pub const SEAL_TO_MAGIC: &[u8; 4] = b"FQK1";

fn seal_to_aad(context: &str, ct: &[u8]) -> Vec<u8> {
    [
        b"fashionablyquick seal-to v1|",
        context.as_bytes(),
        b"|",
        &Sha256::digest(ct)[..],
    ]
    .concat()
}

fn seal_to_key(shared: &[u8], recipient: &PublicIdentity, ct: &[u8], context: &str) -> SecretKey {
    // Bind the key to the recipient and ciphertext as well as the purpose.
    let info = [
        b"fashionablyquick seal-to key v1|".as_slice(),
        context.as_bytes(),
        b"|",
        &Sha256::digest(&recipient.kem)[..],
        &Sha256::digest(ct)[..],
    ]
    .concat();
    let mut k = [0u8; 32];
    hkdf_expand(shared, &info, &mut k);
    SecretKey::from_bytes(k)
}

/// Encrypts `plaintext` so only `recipient` can read it.
///
/// ```text
/// "FQK1" | X-Wing ciphertext (1120) | envelope under HKDF(shared secret, context, recipient, ciphertext)
/// ```
pub fn seal_to(
    recipient: &PublicIdentity,
    context: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let ek = x_wing::EncapsulationKey::try_from(recipient.kem.as_slice())
        .map_err(|_| CryptoError::Malformed("X-Wing key"))?;
    let (ct, shared) = ek.encapsulate_with_rng(&mut os_rng());
    let ct_bytes = ct.as_slice();
    let key = seal_to_key(shared.as_slice(), recipient, ct_bytes, context);
    let body = envelope::seal(&key, &seal_to_aad(context, ct_bytes), plaintext)?;
    Ok([&SEAL_TO_MAGIC[..], ct_bytes, &body].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify() {
        let me = DeviceIdentity::generate().unwrap();
        let p = me.public();
        let sig = me.sign("sync-op", b"op bytes").unwrap();
        assert!(p.verify("sync-op", b"op bytes", &sig).is_ok());
        assert_eq!(
            p.verify("sync-op", b"op bytez", &sig),
            Err(CryptoError::BadSignature)
        );
        assert_eq!(
            p.verify("share-invite", b"op bytes", &sig),
            Err(CryptoError::BadSignature)
        );
        let other = DeviceIdentity::generate().unwrap().public();
        assert_eq!(
            other.verify("sync-op", b"op bytes", &sig),
            Err(CryptoError::BadSignature)
        );
    }

    #[test]
    fn both_signature_halves_are_required() {
        let me = DeviceIdentity::generate().unwrap();
        let p = me.public();
        let good = me.sign("c", b"m").unwrap();
        let other = me.sign("c", b"different").unwrap();
        // Ed25519 half from a different message.
        let mixed = HybridSignature {
            ed: other.ed,
            dsa: good.dsa.clone(),
        };
        assert!(p.verify("c", b"m", &mixed).is_err());
        // ML-DSA half from a different message.
        let mixed = HybridSignature {
            ed: good.ed,
            dsa: other.dsa.clone(),
        };
        assert!(p.verify("c", b"m", &mixed).is_err());
        // Each byte of the signature matters.
        let bytes = good.to_bytes();
        for i in (0..bytes.len()).step_by(97) {
            let mut t = bytes.clone();
            t[i] ^= 1;
            let s = HybridSignature::from_bytes(&t).unwrap();
            assert!(p.verify("c", b"m", &s).is_err(), "byte {i}");
        }
    }

    #[test]
    fn seal_to_round_trip() {
        let friend = DeviceIdentity::generate().unwrap();
        let sealed = seal_to(&friend.public(), "share/abc", b"share key").unwrap();
        assert_eq!(
            friend.open_from("share/abc", &sealed).unwrap(),
            b"share key"
        );
        assert!(friend.open_from("share/xyz", &sealed).is_err());
        let stranger = DeviceIdentity::generate().unwrap();
        assert!(stranger.open_from("share/abc", &sealed).is_err());
    }

    #[test]
    fn seal_to_tamper_is_rejected() {
        let friend = DeviceIdentity::generate().unwrap();
        let sealed = seal_to(&friend.public(), "c", b"k").unwrap();
        for i in (0..sealed.len()).step_by(37) {
            let mut t = sealed.clone();
            t[i] ^= 0x10;
            assert!(friend.open_from("c", &t).is_err(), "byte {i}");
        }
    }

    #[test]
    fn identity_survives_storage() {
        let master = SecretKey::generate().unwrap();
        let me = DeviceIdentity::generate().unwrap();
        let stored = me.seal(&master).unwrap();
        let back = DeviceIdentity::open(&master, &stored).unwrap();
        assert_eq!(back.public(), me.public());
        assert!(DeviceIdentity::open(&SecretKey::generate().unwrap(), &stored).is_err());
    }

    #[test]
    fn public_identity_encoding() {
        let p = DeviceIdentity::generate().unwrap().public();
        let b = p.to_bytes();
        assert_eq!(PublicIdentity::from_bytes(&b).unwrap(), p);
        assert!(PublicIdentity::from_bytes(&b[..b.len() - 1]).is_err());
        assert!(PublicIdentity::from_bytes(&[b.clone(), vec![0]].concat()).is_err());
        assert_eq!(p.fingerprint().split(' ').count(), 8);
        assert_ne!(
            p.fingerprint(),
            DeviceIdentity::generate().unwrap().public().fingerprint()
        );
    }
}
