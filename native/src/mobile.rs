//! Commands only Android can carry out (UnifiedPush, WorkManager, other apps); elsewhere they
//! say so.

#[cfg(target_os = "android")]
use crate::android as a;

fn only_android() -> String {
    "only on Android".into()
}

/// `push_register`: the UnifiedPush endpoint to give the relay.
#[tauri::command]
pub async fn push_register() -> Result<String, String> {
    #[cfg(target_os = "android")]
    return tauri::async_runtime::spawn_blocking(a::push_register)
        .await
        .map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "android"))]
    Err(only_android())
}

/// `push_unregister`
#[tauri::command]
pub async fn push_unregister() -> Result<(), String> {
    #[cfg(target_os = "android")]
    return a::push_unregister();
    #[cfg(not(target_os = "android"))]
    Err(only_android())
}

/// `backup_schedule`: background backups every `hours` (0 stops them).
#[tauri::command]
pub async fn backup_schedule(
    hours: u32,
    wifi_only: bool,
    charging_only: bool,
) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return a::schedule_backups(hours, wifi_only, charging_only);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (hours, wifi_only, charging_only);
        Err(only_android())
    }
}

/// `open_app`: opens F-Droid or Obtainium to update this app there.
#[tauri::command]
pub async fn open_app(package: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return a::open_app(&package);
    #[cfg(not(target_os = "android"))]
    {
        let _ = package;
        Err(only_android())
    }
}

/// Debug builds only: hands an APK at `path` to the system installer (tests the hand-off without
/// a release). Release builds refuse.
#[tauri::command]
pub async fn debug_install_apk(path: String) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Err("debug builds only".into());
    }
    #[cfg(target_os = "android")]
    return a::install_apk(std::path::Path::new(&path));
    #[cfg(not(target_os = "android"))]
    {
        let _ = path;
        Err(only_android())
    }
}
