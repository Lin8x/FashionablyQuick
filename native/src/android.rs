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

fn call(cmd: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let h = HANDLE.get().ok_or("the Android keystore isn't ready")?;
    let v: serde_json::Value = h
        .run_mobile_plugin(cmd, serde_json::json!({ "data": B64.encode(data) }))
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

/// The master key, unwrapped by the Android Keystore.
pub fn load() -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(sealed_file()?) {
        Ok(sealed) => call("open", &sealed).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Wraps the master key with the Android Keystore and keeps the result in the app's private
/// folder; read back before it counts as stored.
pub fn store(key: &[u8]) -> Result<(), String> {
    let sealed = call("seal", key)?;
    crate::keys::write_file_0600(&sealed_file()?, &sealed)?;
    match load()? {
        Some(back) if back == key => Ok(()),
        _ => Err("the Android keystore didn't keep the key".into()),
    }
}

/// Removes the wrapped key and the keystore entry.
pub fn delete() {
    if let Ok(f) = sealed_file() {
        let _ = std::fs::remove_file(f);
    }
    if let Some(h) = HANDLE.get() {
        let _ = h.run_mobile_plugin::<serde_json::Value>("forget", ());
    }
}
