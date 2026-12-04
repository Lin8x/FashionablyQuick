# Design decisions

Short records of choices that aren't obvious from the code, with the reasons.

## Background removal stays in WebAssembly in the native apps (December 2026)

**Choice.** The desktop and Android apps remove photo backgrounds with the same on-device
onnxruntime-web (WebAssembly) and u2netp model as the web app, not with native onnxruntime
through the `ort` crate.

**Measured.** u2netp (4.6 MB) with onnxruntime-web's WebAssembly backend, one thread, on an
AMD Ryzen 5 9600X under Node 22: the model loads in 181 ms and one 320×320 inference takes about
925 ms (six runs: 974, 928, 925, 924, 922, 925 ms); the process used about 400 MB of memory.
Native `ort` wasn't measured.

**Reasons.**

- It's done once per photo, when you add it, in the background. Under a second on a desktop is
  already acceptable; a faster native runtime wouldn't change what people experience much.
- Native onnxruntime is a C++ library of roughly 15 to 20 MB per platform, built or downloaded
  separately for each of the six desktop targets and four Android ABIs, with its own update and
  supply-chain story. The WebAssembly runtime is one file shared by every platform, already
  pinned and verified.
- One implementation means the browser, desktop and Android results are identical, and one test
  covers them.

**Would change if** phones turn out too slow in practice (to be measured on real devices), or
larger models are adopted. Multi-threaded WebAssembly (which needs cross-origin isolation) is the
first thing to try before native code.

## Desktop biometric unlock is a system check, not a bound key

Android binds the master key to a fingerprint, face or screen-lock check (a Keystore key that
requires authentication). On Windows and macOS the OS keystores the apps use through `keyring`
can't tie an item to Windows Hello or Touch ID, so the app asks the system to verify the person
before reading the key. It protects against someone at the unlocked computer, not against
malware running as the user; a passphrase lock does more there. See
[encryption.md](encryption.md).

## Updates are verified with OpenPGP, not the Tauri updater's minisign

One OpenPGP key signs `SHA256SUMS` for every platform, the install scripts and people checking by
hand. The app verifies with it (rPGP) instead of a second, minisign-only updater key, and
`latest.json` lists SHA-256 values rather than minisign signatures.
