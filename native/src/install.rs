//! How this copy was installed, so updates go through the right channel.
//!
//! A copy installed by a package manager is updated by that package manager: the app shows the
//! command (and never replaces files the package manager owns). A direct download (AppImage,
//! Windows installer, macOS disk image, portable zip, tarball) can update itself through the
//! Tauri updater, after checking the release's signed SHA256SUMS. Android hands over to F-Droid
//! or Obtainium when they installed it, and otherwise offers the APK.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// The kinds of install the app recognizes.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Linux AppImage (self-updates; has update information).
    Appimage,
    /// Flatpak (Flathub).
    Flatpak,
    /// Snap.
    Snap,
    /// Nix store.
    Nix,
    /// Homebrew (macOS cask or Linux formula).
    Homebrew,
    /// Debian package (apt, or PolicyKit-installed .deb).
    Deb,
    /// RPM (dnf, COPR, OBS, zypper).
    Rpm,
    /// Arch User Repository.
    Aur,
    /// Windows Package Manager.
    Winget,
    /// Scoop.
    Scoop,
    /// Chocolatey.
    Choco,
    /// Windows installer (exe or msi) from the releases page.
    WindowsInstaller,
    /// macOS app from the disk image.
    MacApp,
    /// A portable zip or tarball (a `portable` marker file next to the program).
    Portable,
    /// Android, installed from the APK.
    Apk,
    /// Android, installed by F-Droid.
    Fdroid,
    /// Android, installed by Obtainium.
    Obtainium,
    /// A development build or something unrecognized.
    Unknown,
}

/// How to update this install.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    /// What it is.
    pub kind: Kind,
    /// The app can download and install updates itself.
    pub self_update: bool,
    /// The command that updates it, when a package manager owns it.
    pub command: Option<String>,
    /// The app's version.
    pub version: String,
    /// The app that updates this one (F-Droid or Obtainium), to open from the app.
    pub hand_off: Option<String>,
}

/// What detection looks at (an interface so tests can describe any system).
pub struct Facts<'a> {
    /// The program's own path.
    pub exe: &'a Path,
    /// An environment variable.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Whether a file exists.
    pub exists: &'a dyn Fn(&Path) -> bool,
    /// `windows`, `macos`, `linux`, `android`...
    pub os: &'a str,
}

const PKG: &str = "fashionablyquick";

/// Works out the install kind.
pub fn detect(f: &Facts) -> Kind {
    let exe = f.exe.to_string_lossy().replace('\\', "/").to_lowercase();
    let env = |k: &str| (f.env)(k).filter(|v| !v.is_empty());
    match f.os {
        "linux" => {
            if env("APPIMAGE").is_some() {
                Kind::Appimage
            } else if env("FLATPAK_ID").is_some() || (f.exists)(Path::new("/.flatpak-info")) {
                Kind::Flatpak
            } else if env("SNAP").is_some() || exe.starts_with("/snap/") {
                Kind::Snap
            } else if exe.starts_with("/nix/store/") {
                Kind::Nix
            } else if exe.contains("/linuxbrew/") || exe.contains("/cellar/") {
                Kind::Homebrew
            } else if (f.exists)(&Path::new("/var/lib/dpkg/info").join(format!("{PKG}.list"))) {
                Kind::Deb
            } else if (f.exists)(&Path::new("/var/lib/pacman/local").join(PKG)) || pacman_has(f) {
                Kind::Aur
            } else if exe.starts_with("/usr/")
                && ((f.exists)(Path::new("/var/lib/rpm"))
                    || (f.exists)(Path::new("/usr/lib/sysimage/rpm")))
            {
                Kind::Rpm
            } else if portable(f) {
                Kind::Portable
            } else {
                Kind::Unknown
            }
        }
        "macos" => {
            if exe.contains("/caskroom/") || exe.contains("/cellar/") || exe.contains("/homebrew/")
            {
                Kind::Homebrew
            } else if exe.contains(".app/contents/macos/") {
                Kind::MacApp
            } else {
                Kind::Unknown
            }
        }
        "windows" => {
            if exe.contains("/microsoft/winget/packages/") {
                Kind::Winget
            } else if exe.contains("/scoop/apps/") {
                Kind::Scoop
            } else if exe.contains("/chocolatey/") {
                Kind::Choco
            } else if portable(f) {
                Kind::Portable
            } else if exe.contains("/program files") || exe.contains("/appdata/local/") {
                Kind::WindowsInstaller
            } else {
                Kind::Unknown
            }
        }
        "android" => match env("FQ_INSTALLER").as_deref() {
            Some("org.fdroid.fdroid") | Some("org.fdroid.basic") => Kind::Fdroid,
            Some("dev.imranr.obtainium") | Some("dev.imranr.obtainium.fdroid") => Kind::Obtainium,
            _ => Kind::Apk,
        },
        _ => Kind::Unknown,
    }
}

fn pacman_has(f: &Facts) -> bool {
    // pacman keeps `/var/lib/pacman/local/<name>-<version>-<rel>/`.
    std::fs::read_dir("/var/lib/pacman/local")
        .map(|d| {
            d.flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{PKG}-"))
            })
        })
        .unwrap_or(false)
        && f.exe.starts_with("/usr/")
}

fn portable(f: &Facts) -> bool {
    f.exe
        .parent()
        .is_some_and(|d| (f.exists)(&d.join("portable")))
}

/// The update command for package-manager installs.
pub fn command(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Flatpak => "flatpak update io.github.lin8x.fashionablyquick",
        Kind::Snap => "sudo snap refresh fashionablyquick",
        Kind::Nix => "nix profile upgrade fashionablyquick",
        Kind::Homebrew => "brew upgrade fashionablyquick",
        Kind::Deb => "sudo apt update && sudo apt install --only-upgrade fashionablyquick",
        Kind::Rpm => "sudo dnf upgrade fashionablyquick",
        Kind::Aur => "yay -Syu fashionablyquick",
        Kind::Winget => "winget upgrade Lin8x.FashionablyQuick",
        Kind::Scoop => "scoop update fashionablyquick",
        Kind::Choco => "choco upgrade fashionablyquick",
        _ => return None,
    })
}

/// The installer package for a hand-off, if this copy came from one.
pub fn hand_off(kind: Kind, installer: Option<&str>) -> Option<String> {
    match kind {
        Kind::Fdroid | Kind::Obtainium => installer.map(str::to_owned),
        _ => None,
    }
}

/// Whether a PolicyKit prompt can install a verified .deb or .rpm (`pkexec` is present).
pub fn pkexec_available() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("pkexec").is_file()))
}

/// Whether the app may replace itself.
pub fn self_updates(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Appimage | Kind::WindowsInstaller | Kind::MacApp | Kind::Portable | Kind::Apk
    )
}

fn os_name() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else {
        std::env::consts::OS
    }
}

/// This install.
pub fn current() -> Install {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(""));
    let env = |k: &str| {
        #[cfg(target_os = "android")]
        if k == "FQ_INSTALLER" {
            return crate::android::INSTALLER.get().cloned();
        }
        std::env::var(k).ok()
    };
    let exists = |p: &Path| p.exists();
    let kind = detect(&Facts {
        exe: &exe,
        env: &env,
        exists: &exists,
        os: os_name(),
    });
    let installer = env("FQ_INSTALLER");
    Install {
        kind,
        self_update: self_updates(kind)
            || (matches!(kind, Kind::Deb | Kind::Rpm) && pkexec_available()),
        command: command(kind).map(str::to_owned),
        version: fq_core::VERSION.to_owned(),
        hand_off: hand_off(kind, installer.as_deref()),
    }
}

/// `install_info`: how this copy updates.
#[tauri::command]
pub fn install_info() -> Install {
    current()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(os: &str, exe: &str, vars: &[(&str, &str)], files: &[&str]) -> Kind {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        let env = move |k: &str| vars.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
        let exists = move |p: &Path| files.iter().any(|f| f == p);
        detect(&Facts {
            exe: Path::new(exe),
            env: &env,
            exists: &exists,
            os,
        })
    }

    #[test]
    fn linux_installs() {
        assert_eq!(
            kind(
                "linux",
                "/tmp/.mount_fq/usr/bin/fashionablyquick",
                &[("APPIMAGE", "/home/a/FQ.AppImage")],
                &[]
            ),
            Kind::Appimage
        );
        assert_eq!(
            kind(
                "linux",
                "/app/bin/fashionablyquick",
                &[("FLATPAK_ID", "io.github.lin8x.fashionablyquick")],
                &[]
            ),
            Kind::Flatpak
        );
        assert_eq!(
            kind(
                "linux",
                "/snap/fashionablyquick/12/usr/bin/fashionablyquick",
                &[],
                &[]
            ),
            Kind::Snap
        );
        assert_eq!(
            kind(
                "linux",
                "/nix/store/abc-fashionablyquick/bin/fashionablyquick",
                &[],
                &[]
            ),
            Kind::Nix
        );
        assert_eq!(
            kind(
                "linux",
                "/home/linuxbrew/.linuxbrew/Cellar/fashionablyquick/0.2.0/bin/fq",
                &[],
                &[]
            ),
            Kind::Homebrew
        );
        assert_eq!(
            kind(
                "linux",
                "/usr/bin/fashionablyquick",
                &[],
                &["/var/lib/dpkg/info/fashionablyquick.list"]
            ),
            Kind::Deb
        );
        assert_eq!(
            kind("linux", "/usr/bin/fashionablyquick", &[], &["/var/lib/rpm"]),
            Kind::Rpm
        );
        assert_eq!(
            kind(
                "linux",
                "/home/a/fq/fashionablyquick",
                &[],
                &["/home/a/fq/portable"]
            ),
            Kind::Portable
        );
        assert_eq!(
            kind(
                "linux",
                "/home/a/src/target/debug/fashionablyquick",
                &[],
                &[]
            ),
            Kind::Unknown
        );
    }

    #[test]
    fn windows_and_macos_installs() {
        assert_eq!(
            kind(
                "windows",
                r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\Lin8x.FashionablyQuick\fq.exe",
                &[],
                &[]
            ),
            Kind::Winget
        );
        assert_eq!(
            kind(
                "windows",
                r"C:\Users\a\scoop\apps\fashionablyquick\current\fq.exe",
                &[],
                &[]
            ),
            Kind::Scoop
        );
        assert_eq!(
            kind(
                "windows",
                r"C:\ProgramData\chocolatey\lib\fashionablyquick\tools\fq.exe",
                &[],
                &[]
            ),
            Kind::Choco
        );
        assert_eq!(
            kind(
                "windows",
                r"C:\Program Files\FashionablyQuick\fashionablyquick.exe",
                &[],
                &[]
            ),
            Kind::WindowsInstaller
        );
        assert_eq!(
            kind(
                "macos",
                "/opt/homebrew/Caskroom/fashionablyquick/0.2.0/FashionablyQuick.app/Contents/MacOS/fq",
                &[],
                &[]
            ),
            Kind::Homebrew
        );
        assert_eq!(
            kind(
                "macos",
                "/Applications/FashionablyQuick.app/Contents/MacOS/fashionablyquick",
                &[],
                &[]
            ),
            Kind::MacApp
        );
    }

    #[test]
    fn android_installers_and_commands() {
        assert_eq!(
            kind("android", "", &[("FQ_INSTALLER", "org.fdroid.fdroid")], &[]),
            Kind::Fdroid
        );
        assert_eq!(
            kind(
                "android",
                "",
                &[("FQ_INSTALLER", "dev.imranr.obtainium")],
                &[]
            ),
            Kind::Obtainium
        );
        assert_eq!(kind("android", "", &[], &[]), Kind::Apk);
        assert!(
            self_updates(Kind::Appimage) && !self_updates(Kind::Deb) && !self_updates(Kind::Fdroid)
        );
        assert_eq!(
            command(Kind::Winget),
            Some("winget upgrade Lin8x.FashionablyQuick")
        );
        assert_eq!(command(Kind::MacApp), None);
    }
}
