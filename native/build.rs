//! Generates the Tauri context (config, icons, capabilities), and builds in the release signing
//! key once it's published (docs/release-key.asc and docs/release-key.fingerprint, written by
//! scripts/keys.sh). Without them the updater refuses to install, as it can't verify anything.
fn main() {
    for (file, var) in [
        ("../docs/release-key.asc", "FQ_RELEASE_KEY"),
        ("../docs/release-key.fingerprint", "FQ_RELEASE_FINGERPRINT"),
    ] {
        println!("cargo:rerun-if-changed={file}");
        let value = std::fs::read_to_string(file).unwrap_or_default();
        // Cargo env values are one line; the armored key's newlines are escaped and restored.
        println!(
            "cargo:rustc-env={var}={}",
            value.trim().replace('\n', "\\n")
        );
    }
    tauri_build::build()
}
