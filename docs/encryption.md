# Encryption in FashionablyQuick

This describes how the rebuilt app (`crates/fq-core`, version 0.2.0 in development) protects a
closet: the algorithms, how keys are made and kept, and the exact byte formats. It describes the
code as it is now. **The design and code have not been independently audited.** If you find a
problem, please report it privately ([SECURITY.md](../SECURITY.md)).

The 0.1.0 server app (on the `legacy` branch and still in this tree under `apps/`) did not encrypt
data at rest; nothing here applies to it.

## Goals and limits

- A closet lives on the person's devices. On disk, record values, the op log and photos are
  encrypted, so a copied database or backup file reveals no clothing, notes, measurements or
  photos without the keys.
- Sync and sharing go through a relay server that only ever handles ciphertext. The server
  operator can manage invites, quotas and devices but cannot read closets. (The relay server and
  sharing arrive in later phases; the formats it will carry are defined here.)
- Not protected: an unlocked device that is already compromised (malware running as the user can
  read decrypted data in memory or ask the keystore for the key), and metadata listed under
  [What isn't encrypted](#what-isnt-encrypted).

## Algorithms

Every primitive comes from the RustCrypto or dalek crates. FashionablyQuick only combines them.

| Purpose | Algorithm | Crate |
| --- | --- | --- |
| Authenticated encryption | XChaCha20-Poly1305 (256-bit key, 192-bit random nonce) | `chacha20poly1305` 0.11 |
| Key derivation from keys | HKDF-SHA256 | `hkdf` 0.13, `sha2` 0.11 |
| Key derivation from passphrases | Argon2id v1.3 | `argon2` 0.6 |
| Key exchange (to devices and friends) | X-Wing, draft-connolly-cfrg-xwing-kem-06 (X25519 + ML-KEM-768) | `x-wing` 0.1 |
| Signatures | Ed25519 **and** ML-DSA-65 (FIPS 204), both required | `ed25519-dalek` 3, `ml-dsa` 0.1 |
| Passphrase strength | zxcvbn estimate | `zxcvbn` 3 |
| Randomness | the operating system's CSPRNG | `getrandom` 0.4 |

X-Wing's combiner hashes both shared secrets together with the X25519 ciphertext and public key,
so a derived key stays secret as long as either X25519 or ML-KEM-768 holds. A hybrid signature is
valid only when both the Ed25519 and the ML-DSA-65 halves verify, so forging one needs both
schemes broken. ML-DSA signatures are hedged (randomized), with the context string
`fashionablyquick sig v1`.

## Keys

```text
master key (256-bit random)                     kept in the OS keystore
 ├─ wraps the device identity seeds             (meta table, "identity")
 └─ wraps the collection data key (256-bit)     (meta table, "data_key")
      ├─ HKDF → record subkey per (kind, ID)     encrypts that record's values
      ├─ wraps a random file key per photo       encrypts that photo
      ├─ encrypts op bodies and sync batches
      └─ HKDF → backup key                       opens automatic backups on any paired device
recovery passphrase → Argon2id → key             opens a backup's passphrase slot
```

- **Master key.** One per device, random, never leaves the device. On desktop it lives in the OS
  keystore: the macOS Keychain, the Windows Credential Manager or the Linux Secret Service (via
  the `keyring` crate), under service `io.github.lin8x.fashionablyquick`, account
  `master-key-v1`. A new key is used only after reading it back, so a keystore that silently
  drops writes can't strand data. If no keystore can be reached the app refuses, rather than
  falling back to an unprotected key (the desktop app asks for a passphrase lock instead). On
  Android the master key is encrypted with a non-exportable AES-256-GCM key in the Android
  Keystore (alias `fashionablyquick-master-key-wrap`, StrongBox-backed where the phone has
  StrongBox, otherwise the TEE), and the result is kept in the app's private folder
  (`master-key.aks`: 12-byte IV, then ciphertext and tag). With a passphrase lock, on any native
  app, the key is instead sealed with the passphrase (FQW1) in `master-key.fqw` (mode 0600) and
  removed from the keystore. In the browser it's wrapped by a non-extractable WebCrypto key (see
  the web app's `core/keys.ts`). iOS (Keychain) arrives with the SwiftUI app.
- **Collection data key.** One per closet, random, shared by all of the closet's devices. Each
  device stores it wrapped under its own master key. A new device receives it in a signed
  invitation sealed to that device (see [Pairing](#pairing)).
- **Record subkeys** are `HKDF-SHA256(data key, "fashionablyquick record v1|<kind>|<id>")`. A
  ciphertext is bound to its record twice, by its subkey and by its associated data, so it can't
  be moved to another record without detection.
- **Photo file keys** are random per photo and wrapped by the data key, so one photo can later be
  shared by re-wrapping 32 bytes.
- **Backup key** is `HKDF-SHA256(data key, "fashionablyquick backup key v1")`.
- **Key IDs** name keys without revealing them: the first 8 bytes of
  `HKDF-SHA256(key, "fashionablyquick key id v1")`, shown as 16 hex digits.
- **Device identity.** Three 32-byte seeds per device (X-Wing, Ed25519, ML-DSA-65), stored as a
  96-byte value encrypted under the master key. The device ID is the first 16 hex digits of the
  public identity's fingerprint.

Secret keys are wiped from memory when dropped (`zeroize`), and are never printed: their `Debug`
output shows only the key ID.

## Passphrases

- New derivations use Argon2id with at least **256 MiB** of memory, one lane, and an iteration
  count calibrated so one derivation takes about a second on the device (1 to 10 iterations;
  3 when not calibrated).
- Stored parameters are accepted only within bounds (memory up to 4 GiB, 1 to 64 iterations,
  1 to 16 lanes), so a hostile file can't demand unbounded memory or time.
- Passphrases are normalized to Unicode NFC before derivation, so the same words typed on
  different systems give the same key.
- Salts are 16 random bytes.
- The strength meter is zxcvbn's estimate (score 0 to 4; the app accepts 3 or more without a
  warning). The app name and the person's own words can be passed in so passphrases built on
  them score lower. Its warnings and suggestions are English text from zxcvbn.

## Byte formats

All integers are big-endian.

### Envelope (`FQE`)

The building block for everything else.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 3 | magic `FQE` |
| 3 | 1 | format version, `1` |
| 4 | 1 | algorithm, `1` = XChaCha20-Poly1305 |
| 5 | 8 | key ID of the key that encrypted it |
| 13 | 24 | random nonce |
| 37 | n + 16 | ciphertext and Poly1305 tag |

Associated data is the 37-byte header followed by a context string chosen by the caller (for
example `fashionablyquick record v1|item|<id>`). Changing a header byte, using another context or
another key makes decryption fail. A wrong key is reported as such (by key ID) before any
decryption is attempted; for record subkeys the header names the data key.

### Wrapped key

An envelope whose plaintext is the 32-byte key, with context
`fashionablyquick key wrap v1|<purpose>` (for example `collection/<id>`, `photo/<id>`).

### Photo (`FQP1`)

```text
"FQP1" | u16 length of wrapped key | wrapped file key (purpose "photo/<id>") | envelope
```

The photo envelope is encrypted with the file key, context `fashionablyquick photo v1|<id>`.
Files are written atomically (temporary file, fsync, rename) with mode 0600 on Unix, and the
SHA-256 of the plain image is recorded and checked when it is read.

### Passphrase-sealed data (`FQW1`)

```text
"FQW1" | Argon2id parameters (memory KiB, iterations, lanes: 3 × u32) | salt (16) | envelope
```

The 32-byte prefix is part of the envelope's associated data, so changing the parameters or salt
fails authentication instead of quietly deriving another key.

### Sealed to a device (`FQK1`)

```text
"FQK1" | X-Wing ciphertext (1120) | envelope
```

The envelope key is `HKDF-SHA256(X-Wing shared secret, "fashionablyquick seal-to key v1|" ‖
context ‖ "|" ‖ SHA-256(recipient X-Wing key) ‖ SHA-256(ciphertext))`, binding it to the purpose,
the recipient and the ciphertext.

### Public identity and signatures

A public identity is three length-prefixed (u16) fields: X-Wing encapsulation key (1216 bytes),
Ed25519 key (32), ML-DSA-65 verifying key (1952). Its fingerprint is the first 16 bytes of
SHA-256 over that encoding, shown as eight groups of four hex digits for people to compare.

A hybrid signature is the 64-byte Ed25519 signature followed by the ML-DSA-65 signature
(3309 bytes). The signed message is
`"fashionablyquick sig v1|" ‖ u32 length of context ‖ context ‖ "|" ‖ message`, so a signature
made for one purpose (`sync-batch`, `device-invite`) never verifies for another.

### Sync batch (`FQS1`)

```text
"FQS1" | u16 signature length | hybrid signature | envelope
```

The envelope is encrypted with the collection data key, context
`fashionablyquick sync batch v1|<collection id>`. Its plaintext is zstd-compressed JSON: an array
of at most 5,000 ops (32 MiB decompressed at most). The signature (context `sync-batch`) covers
the context string and the whole envelope. Receivers accept a batch only from a paired, not
removed device, and only if every op inside carries that device's ID. A batch from a device not
yet known is held and retried after later batches, which may introduce it.

### Backup (`FQB1`)

```text
"FQB1" | format version (1) | slot count (1 to 8) | slots | envelope
slot = type (u8) | u16 length | data
  type 1, passphrase: Argon2id parameters (12) | salt (16) | wrapped file key
  type 2, key:        wrapped file key (its envelope header names the key's ID)
```

Each backup has a fresh random file key; every slot wraps it (purpose `backup-file-key`). The
body envelope is encrypted with the file key; its associated data is
`"fashionablyquick backup v1|"` followed by every byte before the body, so slots can't be added,
removed or changed. Its plaintext is zstd-compressed:

```text
u32 manifest length | manifest JSON | photo bytes, in manifest order
```

The manifest holds the format name, version, app version, creation time, the records (items,
outfits, profile, wear history, preferences), and each photo's ID, item, variant, size and
SHA-256. Opening checks decompressed size (1 GiB at most), record counts, validity, unique IDs,
outfit references, photo ownership and every photo checksum before anything is restored.

Automatic backups carry a key slot for the backup key. A recovery passphrase slot can be added;
to avoid asking for the passphrase on every scheduled backup, the app can keep the derived key
(wrapped under the master key) and add the slot from it.

## Pairing

1. The new device shows its public identity (QR code) and fingerprint.
2. A paired device checks the fingerprint with the person, records the new device in the synced
   device list, and creates an invitation: the collection ID and data key sealed to the new device
   (context `device-invite`), signed with its own identity.
3. The new device checks the signature against the inviter's identity (whose fingerprint the
   person also checked), opens the invitation, and stores the data key under its own master key.
   Until the device list reaches it by sync, it trusts only the inviter.

Any paired device can add devices. Removing a device marks it revoked in the synced device list;
its later batches are refused by every device once that change arrives.

## Key rotation

Removing a device marks it revoked and rotates the collection key: the removing device makes a
new key (the next epoch), seals it to every remaining device, and signs the update.

```text
"FQR1" | u16 signature length | hybrid signature ("key-update") | payload JSON
payload = { collection, epoch, keyId, entries: { <device id>: base64(sealed to that device) } }
sealed plaintext = u32 epoch | 32-byte key        (context "key-update/<collection id>")
```

Each device keeps every key generation (each wrapped under its master key). New data is sealed
with the current key; older data opens with the key its envelope header names. A batch sealed
with a key that hasn't arrived yet is held and applied when the key update comes. If two devices
rotate at the same time, everyone ends up with both keys and uses the one with the highest epoch
(ties broken by key ID). A device paired later receives every generation, so it can read all
history. The removed device keeps what it already had but can't read anything written after the
rotation.

## Friend shares

A share is read-only access for chosen friend devices to everything, or to chosen items and
outfits (outfits bring the items and photos they show). Measurements, wear history and
preferences are never shared.

- Each share has a random key, stored in the owner's synced share record (encrypted like any
  field), so all the owner's devices can publish it.
- **Invitation**, one per friend device: `u32 signature length | signature ("share-invite") |
  share ID (36) | sealed to that device (context "share-invite/<share id>")`. The sealed JSON
  holds the share ID, name, key and the owner's device public keys. The friend checks the
  signature against the owner device whose fingerprint they compared.
- **Package**: `"FQH1" | u16 signature length | signature ("share-package") | share ID (36) |
  u64 sequence | FQB1 backup with a key slot for the share key`. The friend accepts it only if an
  owner device signed it and its sequence is newer than the last one, so the relay can't swap
  in another closet or roll a share back.
- **Revocation**: `"FQX1" | u16 signature length | signature ("share-revoke") | share ID`. The
  owner stops publishing and clears the key from the share record; the friend's app deletes its
  copy when the notice arrives. Nothing can make a friend forget what they already saw.

The friend keeps received shares in their own replica, encrypted under their own collection key.

## Storage at rest

A replica directory holds `closet.db` (SQLite, mode 0600, `secure_delete` on) and
`media/<photo id>.fqp`. Encrypted in the database:

- field values, sealed as records of kind `field` with ID `<kind>/<record>/<field>/<op id>`,
- op bodies, sealed as records of kind `op` with the op ID,
- materialized records, sealed under their own kind and ID,
- the device identity and the wrapped data key.

### What isn't encrypted

Table structure; record kinds and IDs (random UUIDs); field names; timestamps and device IDs on
ops; whether a record is deleted; photo IDs, which item they belong to, their variant, size and
SHA-256; held-back sync batches' reason and sender. On the relay server: batch sizes, timing and
which device sent them. With notifications on, the relay also keeps the device's push endpoint, and
the browser's push service (Google, Mozilla, Apple or Microsoft, or your UnifiedPush distributor)
sees when the relay wakes that device. Pushes are empty: no closet data goes through them.

## Tests

`crates/fq-core/tests/kat.rs` runs published test vectors through the same functions the app
uses:

- XChaCha20-Poly1305: draft-irtf-cfrg-xchacha-03, appendix A.3.1
- X-Wing: draft-connolly-cfrg-xwing-kem-06 test vectors (key generation from seed, decapsulation)
- Ed25519: RFC 8032, section 7.1, TEST 1 (public key from secret key)
- ML-DSA-65: the IETF LAMPS example key with seed 00..1f (public key from seed)

It also pins regression vectors for this app's own formats (key IDs, an envelope, a record
subkey, an Argon2id derivation), so a change that would stop existing data from opening fails
the build. The key ID and subkey vectors were cross-checked against an independent HKDF-SHA256
implementation; the Argon2id vector is pinned from this implementation only.

Unit tests cover tampering (every bit of envelopes, records, photos and backup headers),
truncation, wrong keys and passphrases, context binding, both signature halves being required,
hostile Argon2 parameters, and sync scenarios (concurrent edits, delete versus edit, clock skew,
duplicate delivery, restart mid-sync, unknown and removed devices, and convergence of three
devices under randomized delivery).

## Known gaps

- **No independent audit** of the design or code.
- **Shares and device removal.** Rotating the collection key doesn't rotate the keys of
  existing shares, which a removed device of the owner knew. Revoke and re-create a share to
  cut it off.
- **The OS keystore test** runs only by hand (`cargo test -- --ignored` on a desktop session), not
  in CI. The Android Keystore path was tested on an Android 15 emulator (no StrongBox there), not
  yet on a phone. With the fingerprint/face lock on, Android only releases the key after the check (a Keystore key
  requiring authentication); on Windows and macOS the lock is a system check (Windows Hello,
  Touch ID) before the app reads the keystore item, which doesn't stop code running as the same
  user from reading it.
- **Backups are built in memory**, not streamed; very large photo collections need a lot of RAM.
- **Field history isn't compacted**: every field version is kept so conflicts are computed
  exactly. Compaction needs knowing what every device has seen, which comes with the relay.
- **Post-quantum signatures for releases** (ML-DSA in OpenPGP) are tracked separately; release
  signing isn't part of this crate.
