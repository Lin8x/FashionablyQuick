//! Passphrases: Argon2id key derivation, passphrase-sealed data, and a strength meter.
//!
//! New derivations use at least 256 MiB of memory, with the iteration count tuned so one
//! derivation takes about a second on the device ([`KdfParams::calibrate`]). The parameters are
//! stored next to the salt, so data sealed on a fast desktop still opens on a slower phone (more
//! slowly). Passphrases are normalized to Unicode NFC first, so the same words typed on
//! different systems give the same key.

use super::{CryptoError, SecretKey, envelope, random_array};
use argon2::{Algorithm, Argon2, Params, Version};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;
use web_time::Instant;
use zeroize::Zeroizing;

/// Minimum memory for new derivations: 256 MiB, in KiB.
pub const MIN_MEMORY_KIB: u32 = 256 * 1024;
/// The most memory this build will use to open something, in KiB (4 GiB). Bounds what a
/// malicious file can demand.
pub const MAX_MEMORY_KIB: u32 = 4 * 1024 * 1024;
/// The most iterations this build will run to open something.
pub const MAX_ITERATIONS: u32 = 64;
/// Salt length in bytes.
pub const SALT_LEN: usize = 16;

/// Argon2id cost parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KdfParams {
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

impl KdfParams {
    /// Parameters for new data. Fails if `memory_kib` is below [`MIN_MEMORY_KIB`].
    pub fn new(memory_kib: u32, iterations: u32, parallelism: u32) -> Result<Self, CryptoError> {
        if memory_kib < MIN_MEMORY_KIB {
            return Err(CryptoError::Parameters(
                "at least 256 MiB of memory is required",
            ));
        }
        Self::accepted(memory_kib, iterations, parallelism)
    }

    /// Parameters read from stored data: anything within this build's bounds, including the
    /// weaker settings an older version or a test may have used.
    pub fn accepted(
        memory_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> Result<Self, CryptoError> {
        if !(1..=16).contains(&parallelism) {
            return Err(CryptoError::Parameters("parallelism must be 1 to 16"));
        }
        if !(1..=MAX_ITERATIONS).contains(&iterations) {
            return Err(CryptoError::Parameters("iterations must be 1 to 64"));
        }
        if memory_kib < 8 * parallelism || memory_kib > MAX_MEMORY_KIB {
            return Err(CryptoError::Parameters("memory is out of range"));
        }
        Ok(Self {
            memory_kib,
            iterations,
            parallelism,
        })
    }

    /// 256 MiB, 3 iterations, 1 lane: the default when there's no time to calibrate.
    pub fn recommended() -> Self {
        Self {
            memory_kib: MIN_MEMORY_KIB,
            iterations: 3,
            parallelism: 1,
        }
    }

    /// 256 MiB and as many iterations (1 to 10) as fit in about `target` on this device.
    pub fn calibrate(target: Duration) -> Self {
        let probe = Self {
            iterations: 1,
            ..Self::recommended()
        };
        let salt = [0u8; SALT_LEN];
        let start = Instant::now();
        let _ = derive_raw("calibration", &salt, &probe);
        let one = start.elapsed().max(Duration::from_millis(1));
        let iterations = (target.as_secs_f64() / one.as_secs_f64())
            .round()
            .clamp(1.0, 10.0) as u32;
        Self {
            iterations,
            ..probe
        }
    }

    /// Cheap parameters for tests only.
    #[cfg(test)]
    pub(crate) fn testing() -> Self {
        Self {
            memory_kib: 64,
            iterations: 1,
            parallelism: 1,
        }
    }

    /// Memory cost in KiB.
    pub fn memory_kib(&self) -> u32 {
        self.memory_kib
    }

    /// Iteration count.
    pub fn iterations(&self) -> u32 {
        self.iterations
    }

    /// Lanes.
    pub fn parallelism(&self) -> u32 {
        self.parallelism
    }

    /// 12 bytes: memory, iterations, parallelism as big-endian u32.
    pub fn to_bytes(&self) -> [u8; 12] {
        let mut b = [0u8; 12];
        b[..4].copy_from_slice(&self.memory_kib.to_be_bytes());
        b[4..8].copy_from_slice(&self.iterations.to_be_bytes());
        b[8..].copy_from_slice(&self.parallelism.to_be_bytes());
        b
    }

    /// Reads [`KdfParams::to_bytes`], applying [`KdfParams::accepted`]'s bounds.
    pub fn from_bytes(b: &[u8; 12]) -> Result<Self, CryptoError> {
        let n = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        Self::accepted(n(0), n(4), n(8))
    }
}

fn derive_raw(passphrase: &str, salt: &[u8], params: &KdfParams) -> Result<SecretKey, CryptoError> {
    let normalized = Zeroizing::new(passphrase.nfc().collect::<String>());
    let p = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(32),
    )
    .map_err(|_| CryptoError::Parameters("rejected by Argon2"))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
        .hash_password_into(normalized.as_bytes(), salt, &mut *out)
        .map_err(|_| CryptoError::Parameters("rejected by Argon2"))?;
    Ok(SecretKey::from_bytes(*out))
}

/// Derives a 256-bit key from a passphrase with Argon2id.
pub fn derive_key(
    passphrase: &str,
    salt: &[u8; SALT_LEN],
    params: &KdfParams,
) -> Result<SecretKey, CryptoError> {
    derive_raw(passphrase, salt, params)
}

/// Magic for passphrase-sealed data.
pub const MAGIC: &[u8; 4] = b"FQW1";
/// Bytes before the envelope: magic, parameters, salt.
pub const PREFIX_LEN: usize = 4 + 12 + SALT_LEN;

/// Encrypts `plaintext` with a key derived from `passphrase`.
///
/// ```text
/// "FQW1" | Argon2id parameters (12) | salt (16) | envelope
/// ```
///
/// The prefix is part of the envelope's associated data, so changing the parameters or salt
/// fails authentication instead of silently deriving another key.
pub fn seal(
    passphrase: &str,
    params: &KdfParams,
    context: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let salt = random_array::<SALT_LEN>()?;
    let key = derive_key(passphrase, &salt, params)?;
    let mut out = Vec::with_capacity(PREFIX_LEN + envelope::OVERHEAD + plaintext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&params.to_bytes());
    out.extend_from_slice(&salt);
    let ctx = [&out[..], context].concat();
    out.extend_from_slice(&envelope::seal(&key, &ctx, plaintext)?);
    Ok(out)
}

/// The parameters a passphrase-sealed blob needs, to warn before a slow derivation.
pub fn params_of(sealed: &[u8]) -> Result<KdfParams, CryptoError> {
    if sealed.len() < PREFIX_LEN || &sealed[..4] != MAGIC {
        return Err(CryptoError::Malformed(
            "not passphrase-protected FashionablyQuick data",
        ));
    }
    KdfParams::from_bytes(sealed[4..16].try_into().expect("12 bytes"))
}

/// Decrypts data made by [`seal`]. A wrong passphrase gives [`CryptoError::Tampered`].
pub fn open(passphrase: &str, context: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let params = params_of(sealed)?;
    let salt: [u8; SALT_LEN] = sealed[16..PREFIX_LEN].try_into().expect("16 bytes");
    let key = derive_key(passphrase, &salt, &params)?;
    let ctx = [&sealed[..PREFIX_LEN], context].concat();
    match envelope::open(&key, &ctx, &sealed[PREFIX_LEN..]) {
        // The key ID comes from the derived key, so a wrong passphrase shows up as a key mismatch.
        Err(CryptoError::WrongKey) => Err(CryptoError::Tampered),
        other => other,
    }
}

/// How strong a passphrase looks, from zxcvbn's estimate.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Strength {
    /// 0 (very weak) to 4 (very strong).
    pub score: u8,
    /// True when the app should accept it without a warning (score 3 or more).
    pub acceptable: bool,
    /// The main problem, in English, if any.
    pub warning: Option<String>,
    /// How to improve it, in English.
    pub suggestions: Vec<String>,
    /// Estimated guesses to crack it.
    pub guesses: u64,
}

/// Rates a passphrase. `user_inputs` are words the passphrase shouldn't lean on (the user's
/// name, the app name); they make matching passphrases score lower.
pub fn strength(passphrase: &str, user_inputs: &[&str]) -> Strength {
    let e = zxcvbn::zxcvbn(passphrase, user_inputs);
    let score = u8::from(e.score());
    Strength {
        score,
        acceptable: score >= 3,
        warning: e
            .feedback()
            .and_then(|f| f.warning())
            .map(|w| w.to_string()),
        suggestions: e
            .feedback()
            .map(|f| f.suggestions().iter().map(|s| s.to_string()).collect())
            .unwrap_or_default(),
        guesses: e.guesses(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_params_require_256_mib() {
        assert!(KdfParams::new(MIN_MEMORY_KIB - 1, 3, 1).is_err());
        assert!(KdfParams::new(MIN_MEMORY_KIB, 3, 1).is_ok());
        assert_eq!(KdfParams::recommended().memory_kib(), MIN_MEMORY_KIB);
    }

    #[test]
    fn stored_params_are_bounded() {
        assert!(KdfParams::accepted(64, 1, 1).is_ok());
        assert!(KdfParams::accepted(MAX_MEMORY_KIB + 1, 1, 1).is_err());
        assert!(KdfParams::accepted(1024, 0, 1).is_err());
        assert!(KdfParams::accepted(1024, 65, 1).is_err());
        assert!(KdfParams::accepted(1024, 1, 0).is_err());
        assert!(KdfParams::accepted(1024, 1, 17).is_err());
        let p = KdfParams::recommended();
        assert_eq!(KdfParams::from_bytes(&p.to_bytes()).unwrap(), p);
    }

    #[test]
    fn seal_open_round_trip() {
        let p = KdfParams::testing();
        let s = seal("correct horse battery staple", &p, b"backup", b"closet").unwrap();
        assert_eq!(params_of(&s).unwrap(), p);
        assert_eq!(
            open("correct horse battery staple", b"backup", &s).unwrap(),
            b"closet"
        );
    }

    #[test]
    fn wrong_passphrase_is_rejected() {
        let s = seal("right", &KdfParams::testing(), b"c", b"x").unwrap();
        assert_eq!(open("wrong", b"c", &s), Err(CryptoError::Tampered));
        assert_eq!(open("Right", b"c", &s), Err(CryptoError::Tampered));
        assert_eq!(open("", b"c", &s), Err(CryptoError::Tampered));
    }

    #[test]
    fn changed_params_or_salt_are_rejected() {
        let s = seal("pw", &KdfParams::testing(), b"c", b"x").unwrap();
        for i in 0..PREFIX_LEN {
            let mut t = s.clone();
            t[i] ^= 0x01;
            assert!(open("pw", b"c", &t).is_err(), "prefix byte {i} accepted");
        }
    }

    #[test]
    fn unicode_forms_give_the_same_key() {
        // "é" precomposed versus "e" + combining acute accent.
        let s = seal("caf\u{e9}", &KdfParams::testing(), b"c", b"x").unwrap();
        assert_eq!(open("cafe\u{301}", b"c", &s).unwrap(), b"x");
    }

    #[test]
    fn a_hostile_file_cannot_demand_unbounded_memory() {
        let mut s = seal("pw", &KdfParams::testing(), b"c", b"x").unwrap();
        s[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(matches!(
            open("pw", b"c", &s),
            Err(CryptoError::Parameters(_))
        ));
    }

    #[test]
    fn real_parameters_derive_in_reasonable_time() {
        // One derivation at the production minimum (256 MiB); proves the settings are usable.
        let start = Instant::now();
        let k = derive_key(
            "passphrase",
            &[1; SALT_LEN],
            &KdfParams::new(MIN_MEMORY_KIB, 1, 1).unwrap(),
        )
        .unwrap();
        assert_ne!(k.as_bytes(), &[0u8; 32]);
        assert!(start.elapsed() < Duration::from_secs(30));
    }

    #[test]
    fn strength_meter() {
        let weak = strength("password1", &[]);
        assert!(weak.score <= 1 && !weak.acceptable);
        assert!(weak.warning.is_some() || !weak.suggestions.is_empty());
        let strong = strength("plum orbit kettle saxophone drizzle", &[]);
        assert!(strong.acceptable, "{strong:?}");
        let named = strength("fashionablyquick2026", &["fashionablyquick"]);
        assert!(!named.acceptable);
    }
}
