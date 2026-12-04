//! Android services from the app's Kotlin plugin (`gen/android/.../FqPlugin.kt`): the Android
//! Keystore (StrongBox where available) and which app installed this one.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::Manager;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};

static HANDLE: OnceLock<PluginHandle<tauri::Wry>> = OnceLock::new();
static DATA: OnceLock<PathBuf> = OnceLock::new();
/// The installing app's package name (empty for a sideloaded APK).
pub static INSTALLER: OnceLock<String> = OnceLock::new();

/// Registers the Kotlin plugin.
pub fn plugin() -> TauriPlugin<tauri::Wry> {
    Builder::new("fq")
        .setup(|app, api| {
            let h = api.register_android_plugin("io.github.lin8x.fashionablyquick", "FqPlugin")?;
            if let Ok(v) = h.run_mobile_plugin::<serde_json::Value>("installer", ()) {
                let _ = INSTALLER.set(v["package"].as_str().unwrap_or_default().to_owned());
            }
            if let Ok(d) = app.path().app_data_dir() {
                let _ = DATA.set(d);
            }
            let _ = HANDLE.set(h);
            Ok(())
        })
        .build()
}

fn call(cmd: &str, data: &[u8], biometric: bool) -> Result<Vec<u8>, String> {
    let h = HANDLE.get().ok_or("the Android keystore isn't ready")?;
    let v: serde_json::Value = h
        .run_mobile_plugin(
            cmd,
            serde_json::json!({ "data": B64.encode(data), "biometric": biometric, "reason": "Unlock your closet" }),
        )
        .map_err(|e| e.to_string())?;
    B64.decode(v["data"].as_str().unwrap_or_default())
        .map_err(|e| e.to_string())
}

fn sealed_file() -> Result<PathBuf, String> {
    Ok(DATA
        .get()
        .ok_or("no app data folder")?
        .join("master-key.aks"))
}

fn biometric_file() -> Result<PathBuf, String> {
    Ok(DATA
        .get()
        .ok_or("no app data folder")?
        .join("master-key.bio.aks"))
}

/// Whether the key needs a fingerprint, face or screen-lock check.
pub fn biometric_enabled() -> bool {
    biometric_file().is_ok_and(|f| f.exists())
}

/// Whether this phone can do the check with a strong biometric (or the screen lock on 11+).
pub fn biometric_available() -> bool {
    HANDLE
        .get()
        .and_then(|h| {
            h.run_mobile_plugin::<serde_json::Value>("biometricAvailable", ())
                .ok()
        })
        .is_some_and(|v| v["available"] == true)
}

/// The master key, unwrapped by the Android Keystore (after a check, with the biometric lock).
pub fn load() -> Result<Option<Vec<u8>>, String> {
    let (file, bio) = if biometric_enabled() {
        (biometric_file()?, true)
    } else {
        (sealed_file()?, false)
    };
    match std::fs::read(file) {
        Ok(sealed) => call("open", &sealed, bio).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Wraps the master key with the Android Keystore and keeps the result in the app's private
/// folder; read back before it counts as stored.
pub fn store(key: &[u8]) -> Result<(), String> {
    let sealed = call("seal", key, false)?;
    crate::keys::write_file_0600(&sealed_file()?, &sealed)?;
    let _ = std::fs::remove_file(biometric_file()?);
    match load()? {
        Some(back) if back == key => Ok(()),
        _ => Err("the Android keystore didn't keep the key".into()),
    }
}

/// Wraps the master key with a Keystore key that only works after a fingerprint, face or
/// screen-lock check (the check happens now, too).
pub fn store_biometric(key: &[u8]) -> Result<(), String> {
    let sealed = call("seal", key, true)?;
    crate::keys::write_file_0600(&biometric_file()?, &sealed)?;
    let _ = std::fs::remove_file(sealed_file()?);
    Ok(())
}

/// Removes the wrapped keys and the keystore entries.
pub fn delete() {
    for f in [sealed_file(), biometric_file()].into_iter().flatten() {
        let _ = std::fs::remove_file(f);
    }
    if let Some(h) = HANDLE.get() {
        let _ = h.run_mobile_plugin::<serde_json::Value>("forget", ());
    }
}

fn plugin_call(cmd: &str, payload: serde_json::Value) -> Result<serde_json::Value, String> {
    HANDLE
        .get()
        .ok_or("Android services aren't ready")?
        .run_mobile_plugin(cmd, payload)
        .map_err(|e| e.to_string())
}

/// Hands a verified APK to the system installer.
pub fn install_apk(path: &std::path::Path) -> Result<(), String> {
    plugin_call(
        "installApk",
        serde_json::json!({ "path": path.display().to_string() }),
    )
    .map(|_| ())
}

/// Opens F-Droid or Obtainium.
pub fn open_app(package: &str) -> Result<(), String> {
    plugin_call("openApp", serde_json::json!({ "packageName": package })).map(|_| ())
}

/// Registers with the UnifiedPush distributor; returns the endpoint for the relay.
pub fn push_register() -> Result<String, String> {
    let v = plugin_call("pushRegister", serde_json::json!({}))?;
    v["endpoint"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "no endpoint".into())
}

/// Stops UnifiedPush.
pub fn push_unregister() -> Result<(), String> {
    plugin_call("pushUnregister", serde_json::json!({})).map(|_| ())
}

/// Schedules background backups every `hours` (0 cancels).
pub fn schedule_backups(hours: u32, wifi_only: bool, charging_only: bool) -> Result<(), String> {
    plugin_call(
        "scheduleBackups",
        serde_json::json!({ "hours": hours, "wifiOnly": wifi_only, "chargingOnly": charging_only }),
    )
    .map(|_| ())
}
