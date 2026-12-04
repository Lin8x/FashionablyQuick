//! In-app updates.
//!
//! - **Check**: the newest GitHub release (stable, or beta to include pre-releases), compared with
//!   this version. The UI checks once a day at a random time and notifies; nothing installs
//!   without the person choosing it.
//! - **Install** (only for copies that update themselves; see [`crate::install`]): downloads the
//!   asset for this platform with `SHA256SUMS` and `SHA256SUMS.asc`, checks the signature against
//!   the release key built into the app and the asset's SHA-256 against the signed list, copies
//!   the closet folder to `backups/before-<version>`, then installs:
//!   - AppImage: replaces the file at `$APPIMAGE` (the old one is kept as `.previous`);
//!   - Windows: runs the downloaded installer, then quits;
//!   - .deb and .rpm copies: `pkexec` (PolicyKit) runs apt-get, dnf, zypper or rpm on the
//!     verified file after the administrator password;
//!   - Android: hands the verified APK to the system installer (the person confirms there);
//!     F-Droid and Obtainium copies are updated by those apps;
//!   - macOS and portable copies: the verified download is saved for the person to open.
//!
//! Until the release key exists (scripts/keys.sh makes it), [`release_key`] is empty and
//! installing refuses: checking still works.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// The release signing key (ASCII-armored OpenPGP public key), from docs/release-key.asc at build
/// time (see build.rs). Empty until scripts/keys.sh has published it.
pub const RELEASE_KEY_ESCAPED: &str = env!("FQ_RELEASE_KEY");
/// Its fingerprint, shown on the verification screen. Empty until the key is published.
pub const RELEASE_FINGERPRINT: &str = env!("FQ_RELEASE_FINGERPRINT");

/// The release key with its line breaks back.
pub fn release_key() -> String {
    RELEASE_KEY_ESCAPED.replace("\\n", "\n")
}
/// Where releases are published.
pub const RELEASES: &str =
    "https://api.github.com/repos/Lin8x/FashionablyQuick/releases?per_page=20";

/// A release newer than this one.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    /// Its version (without the `v`).
    pub version: String,
    /// A pre-release (beta channel).
    pub prerelease: bool,
    /// The release page.
    pub url: String,
    /// The release notes (Markdown).
    pub notes: String,
}

/// Why something couldn't be verified or installed.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum UpdateError {
    /// No release key in this build yet.
    #[error(
        "This build has no release signing key yet, so it can't verify downloads. Update from the releases page."
    )]
    NoReleaseKey,
    /// The signature didn't check out.
    #[error(
        "The release's signature doesn't match the FashionablyQuick release key. Nothing was installed."
    )]
    BadSignature,
    /// The download's checksum isn't the signed one.
    #[error("The download doesn't match the signed checksum. Nothing was installed.")]
    BadChecksum,
    /// The signed list doesn't mention the file.
    #[error("The signed checksum list doesn't include {0}.")]
    NotListed(String),
    /// Something else.
    #[error("{0}")]
    Other(String),
}

/// `1.2.3`, `1.2.3-beta.2` → comparable parts. Pre-releases sort before their release.
pub fn version_key(v: &str) -> (u64, u64, u64, bool, String) {
    let v = v.trim_start_matches('v');
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut n = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
        pre.is_empty(),
        pre.to_owned(),
    )
}

/// Picks the newest release above `current` from the GitHub API's JSON.
pub fn newest(releases: &serde_json::Value, current: &str, beta: bool) -> Option<Available> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true && (beta || r["prerelease"] != true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            Some(Available {
                version: tag.trim_start_matches('v').to_owned(),
                prerelease: r["prerelease"] == true,
                url: r["html_url"].as_str().unwrap_or_default().to_owned(),
                notes: r["body"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .filter(|a| version_key(&a.version) > version_key(current))
        .max_by(|a, b| version_key(&a.version).cmp(&version_key(&b.version)))
}

/// Checks `sums_asc` (a detached, armored OpenPGP signature of `sums`) against `key`, and that
/// `file`'s SHA-256 is listed for `name` in `sums`.
pub fn verify(
    key: &str,
    sums: &[u8],
    sums_asc: &[u8],
    name: &str,
    file: &[u8],
) -> Result<(), UpdateError> {
    use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};
    if key.trim().is_empty() {
        return Err(UpdateError::NoReleaseKey);
    }
    let (key, _) = SignedPublicKey::from_string(key).map_err(|_| UpdateError::BadSignature)?;
    let (sig, _) =
        DetachedSignature::from_armor_single(sums_asc).map_err(|_| UpdateError::BadSignature)?;
    let ok = sig.verify(&key, sums).is_ok()
        || key
            .public_subkeys
            .iter()
            .any(|k| sig.verify(k, sums).is_ok());
    if !ok {
        return Err(UpdateError::BadSignature);
    }
    let want = String::from_utf8_lossy(sums)
        .lines()
        .find_map(|l| {
            let (hash, file_name) = l.split_once(char::is_whitespace)?;
            (file_name.trim().trim_start_matches('*') == name).then(|| hash.to_ascii_lowercase())
        })
        .ok_or_else(|| UpdateError::NotListed(name.to_owned()))?;
    if hex::encode(Sha256::digest(file)) == want {
        Ok(())
    } else {
        Err(UpdateError::BadChecksum)
    }
}

/// The release asset for this platform and install kind.
pub fn asset_name(kind: crate::install::Kind) -> Option<String> {
    use crate::install::Kind;
    // The stable names in scripts/release-assets.sh; the version is in the download path.
    let linux = std::env::consts::ARCH; // x86_64 or aarch64
    let windows = if linux == "aarch64" { "arm64" } else { "x64" };
    Some(match kind {
        Kind::Appimage => format!("FashionablyQuick-Linux-{linux}.AppImage"),
        Kind::WindowsInstaller => format!("FashionablyQuick-Windows-{windows}-setup.exe"),
        Kind::MacApp => "FashionablyQuick-macOS.dmg".into(),
        Kind::Portable if cfg!(windows) => {
            format!("FashionablyQuick-Windows-{windows}-portable.zip")
        }
        Kind::Portable => format!("FashionablyQuick-Linux-{linux}.tar.gz"),
        Kind::Apk => "FashionablyQuick.apk".into(),
        Kind::Deb => format!("FashionablyQuick-Linux-{linux}.deb"),
        Kind::Rpm => format!("FashionablyQuick-Linux-{linux}.rpm"),
        _ => return None,
    })
}

/// Copies the closets folder to `backups/before-<version>` (replacing an older copy).
pub fn backup_closets(data: &Path, version: &str) -> Result<PathBuf, String> {
    let from = data.join("closets");
    let to = data.join("backups").join(format!("before-{version}"));
    let _ = std::fs::remove_dir_all(&to);
    copy_dir(&from, &to).map_err(|e| format!("couldn't back up the closet first: {e}"))?;
    Ok(to)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    if !from.exists() {
        return Ok(());
    }
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dest = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else {
            std::fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Puts a closets backup back (used when the new version can't open the closet).
pub fn restore_closets(data: &Path, version: &str) -> Result<(), String> {
    let from = data.join("backups").join(format!("before-{version}"));
    if !from.exists() {
        return Err("there's no backup from before that update".into());
    }
    let to = data.join("closets");
    let _ = std::fs::remove_dir_all(&to);
    copy_dir(&from, &to).map_err(|e| e.to_string())
}

async fn get(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, UpdateError> {
    let r = client
        .get(url)
        .send()
        .await
        .map_err(|e| UpdateError::Other(e.to_string()))?;
    if !r.status().is_success() {
        return Err(UpdateError::Other(format!("{url} answered {}", r.status())));
    }
    r.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| UpdateError::Other(e.to_string()))
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("FashionablyQuick/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())
}

/// `update_check`: the newest release above this one, if any.
#[tauri::command]
pub async fn update_check(beta: bool) -> Result<Option<Available>, String> {
    let c = client()?;
    let body = get(&c, RELEASES).await.map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(newest(&v, fq_core::VERSION, beta))
}

/// `update_install`: verifies and installs a release (copies that update themselves only).
#[tauri::command]
pub async fn update_install(app: tauri::AppHandle, version: String) -> Result<String, String> {
    use tauri::Manager;
    let install = crate::install::current();
    let kind = install.kind;
    if !install.self_update {
        return Err("This copy is updated by its package manager.".into());
    }
    let release_key = release_key();
    if release_key.is_empty() {
        return Err(UpdateError::NoReleaseKey.to_string());
    }
    let name = asset_name(kind).ok_or("No download for this kind of install.")?;
    let base = format!("https://github.com/Lin8x/FashionablyQuick/releases/download/v{version}");
    let c = client()?;
    let sums = get(&c, &format!("{base}/SHA256SUMS"))
        .await
        .map_err(|e| e.to_string())?;
    let asc = get(&c, &format!("{base}/SHA256SUMS.asc"))
        .await
        .map_err(|e| e.to_string())?;
    let file = get(&c, &format!("{base}/{name}"))
        .await
        .map_err(|e| e.to_string())?;
    verify(&release_key, &sums, &asc, &name, &file).map_err(|e| e.to_string())?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    backup_closets(&data, fq_core::VERSION)?;
    let downloads = data.join("updates");
    std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
    let path = downloads.join(&name);
    std::fs::write(&path, &file).map_err(|e| e.to_string())?;
    match kind {
        crate::install::Kind::Appimage => {
            let target = PathBuf::from(std::env::var("APPIMAGE").map_err(|e| e.to_string())?);
            let previous = target.with_extension("AppImage.previous");
            std::fs::copy(&target, &previous).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            std::fs::rename(&path, &target)
                .or_else(|_| std::fs::copy(&path, &target).map(|_| ()))
                .map_err(|e| e.to_string())?;
            Ok("restart".into())
        }
        crate::install::Kind::WindowsInstaller => {
            std::process::Command::new(&path)
                .arg("/UPDATE")
                .spawn()
                .map_err(|e| e.to_string())?;
            app.exit(0);
            Ok("installing".into())
        }
        crate::install::Kind::Deb | crate::install::Kind::Rpm => {
            // PolicyKit asks for the administrator password, then the package manager installs
            // the file that was just verified.
            let file = path.display().to_string();
            let have = |c: &str| {
                std::env::var_os("PATH")
                    .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(c).is_file()))
            };
            let args: Vec<&str> = if kind == crate::install::Kind::Deb {
                vec!["apt-get", "install", "-y", &file]
            } else if have("dnf") {
                vec!["dnf", "install", "-y", &file]
            } else if have("zypper") {
                vec![
                    "zypper",
                    "--non-interactive",
                    "install",
                    "--allow-unsigned-rpm",
                    &file,
                ]
            } else {
                vec!["rpm", "-U", &file]
            };
            let status = std::process::Command::new("pkexec")
                .args(&args)
                .status()
                .map_err(|e| e.to_string())?;
            if status.success() {
                Ok("restart".into())
            } else {
                Err("The update wasn't installed (the administrator prompt was cancelled or the package manager refused).".into())
            }
        }
        #[cfg(target_os = "android")]
        crate::install::Kind::Apk => {
            crate::android::install_apk(&path)?;
            Ok("installing".into())
        }
        _ => Ok(path.display().to_string()),
    }
}

/// `release_fingerprint`: the release key's fingerprint for the verification screen (empty until
/// the first release).
#[tauri::command]
pub fn release_fingerprint() -> String {
    RELEASE_FINGERPRINT.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = include_str!("../tests/fixtures/test-key.asc");
    const SUMS: &[u8] = include_bytes!("../tests/fixtures/SHA256SUMS");
    const ASC: &[u8] = include_bytes!("../tests/fixtures/SHA256SUMS.asc");
    const FILE: &[u8] = include_bytes!("../tests/fixtures/asset.bin");
    const NAME: &str = "FashionablyQuick-Linux-x86_64.AppImage";

    #[test]
    fn signed_checksums_are_checked() {
        assert_eq!(verify(KEY, SUMS, ASC, NAME, FILE), Ok(()));
        assert_eq!(
            verify(KEY, SUMS, ASC, NAME, b"tampered"),
            Err(UpdateError::BadChecksum)
        );
        let mut forged = SUMS.to_vec();
        forged[0] ^= 1;
        assert_eq!(
            verify(KEY, &forged, ASC, NAME, FILE),
            Err(UpdateError::BadSignature)
        );
        assert_eq!(
            verify(KEY, SUMS, ASC, "other.exe", FILE),
            Err(UpdateError::NotListed("other.exe".into()))
        );
        assert_eq!(
            verify("", SUMS, ASC, NAME, FILE),
            Err(UpdateError::NoReleaseKey)
        );
        // Until scripts/keys.sh publishes it, builds have no key; afterwards it must parse.
        if !release_key().is_empty() {
            use pgp::composed::{Deserializable, SignedPublicKey};
            assert!(SignedPublicKey::from_string(&release_key()).is_ok());
        }
    }

    #[test]
    fn channels_pick_the_newest_newer_release() {
        let r = serde_json::json!([
            { "tag_name": "v0.3.0-beta.1", "prerelease": true, "draft": false, "html_url": "b", "body": "" },
            { "tag_name": "v0.2.1", "prerelease": false, "draft": false, "html_url": "s", "body": "Fixes" },
            { "tag_name": "v0.4.0", "prerelease": false, "draft": true, "html_url": "d", "body": "" },
            { "tag_name": "v0.2.0", "prerelease": false, "draft": false, "html_url": "o", "body": "" }
        ]);
        assert_eq!(newest(&r, "0.2.0", false).unwrap().version, "0.2.1");
        assert_eq!(newest(&r, "0.2.0", true).unwrap().version, "0.3.0-beta.1");
        assert_eq!(newest(&r, "0.2.1", false), None);
        assert!(version_key("0.2.0") > version_key("0.2.0-dev"));
        assert!(version_key("0.10.0") > version_key("0.9.9"));
    }

    #[test]
    fn closets_are_backed_up_and_restored() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("closets/closet")).unwrap();
        std::fs::write(d.path().join("closets/closet/closet.sqlite"), b"v1").unwrap();
        backup_closets(d.path(), "0.2.0").unwrap();
        std::fs::write(d.path().join("closets/closet/closet.sqlite"), b"migrated").unwrap();
        restore_closets(d.path(), "0.2.0").unwrap();
        assert_eq!(
            std::fs::read(d.path().join("closets/closet/closet.sqlite")).unwrap(),
            b"v1"
        );
        assert!(restore_closets(d.path(), "9.9.9").is_err());
    }
}
