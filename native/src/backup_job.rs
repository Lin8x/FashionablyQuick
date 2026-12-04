//! Backups made by the native app itself, without the window: Android runs them from WorkManager
//! (`BackupWorker.kt`, with the person's Wi-Fi and charging choices).
//!
//! The UI hands over a *plan* (how often, how many to keep, the recovery passphrase that backups
//! are sealed with, and the targets to send them to). The plan holds secrets, so it's stored
//! encrypted under a key derived from the closet's master key (`backup-plan.fqe`). When a run is
//! due, the job opens the closet, makes the same encrypted FQB1 backup as the app, keeps it in
//! `backups/auto/` (oldest removed past `keep`), and sends it to SFTP, WebDAV or HTTP targets.
//! S3 targets are sent by the app when it's open (their request signing lives in the web UI).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use fq_core::crypto::{SecretKey, envelope};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const PLAN: &str = "backup-plan.fqe";
const CONTEXT: &[u8] = b"fashionablyquick backup plan v1";

/// What to back up, how often and where.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    /// `daily`, `weekly` or `off`.
    pub every: String,
    /// Backups kept on the device.
    pub keep: usize,
    /// The recovery passphrase backups are sealed with (as in the app), if one is set.
    pub passphrase: Option<String>,
    /// Targets as the UI stores them (`kind`: sftp, webdav, http, s3).
    pub targets: Vec<serde_json::Value>,
    /// Last run (Unix milliseconds) and its result.
    pub last: i64,
    /// What happened last time.
    pub last_result: String,
}

fn plan_key(master: &SecretKey) -> SecretKey {
    master.derive(CONTEXT)
}

/// Saves the plan, encrypted.
pub fn save_plan(dir: &Path, master: &SecretKey, plan: &Plan) -> Result<(), String> {
    let json = serde_json::to_vec(plan).map_err(|e| e.to_string())?;
    let sealed = envelope::seal(&plan_key(master), CONTEXT, &json).map_err(|e| e.to_string())?;
    crate::keys::write_file_0600(&dir.join(PLAN), &sealed)
}

/// Reads the plan (`None` when there isn't one).
pub fn load_plan(dir: &Path, master: &SecretKey) -> Result<Option<Plan>, String> {
    let Ok(sealed) = std::fs::read(dir.join(PLAN)) else {
        return Ok(None);
    };
    let json = envelope::open(&plan_key(master), CONTEXT, &sealed).map_err(|e| e.to_string())?;
    serde_json::from_slice(&json)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Removes the plan.
pub fn clear_plan(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(PLAN));
}

fn interval_ms(every: &str) -> Option<i64> {
    match every {
        "daily" => Some(86_400_000),
        "weekly" => Some(7 * 86_400_000),
        _ => None,
    }
}

/// Where background backups are kept.
pub fn auto_dir(dir: &Path) -> PathBuf {
    dir.join("backups").join("auto")
}

/// Background backups on the device, newest first: (name, size).
pub fn list(dir: &Path) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = std::fs::read_dir(auto_dir(dir))
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".fqbackup"))
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        e.metadata().map(|m| m.len()).unwrap_or(0),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// Runs a backup if one is due. Returns what happened, for the log and the UI.
pub fn run_due(dir: &Path, master: &SecretKey, now_ms: i64) -> Result<String, String> {
    let Some(mut plan) = load_plan(dir, master)? else {
        return Ok("no plan".into());
    };
    let Some(every) = interval_ms(&plan.every) else {
        return Ok("off".into());
    };
    // WorkManager's period isn't exact; allow an hour early.
    if plan.last > 0 && now_ms - plan.last < every - 3_600_000 {
        return Ok("not due".into());
    }
    let path = dir.join("closets").join("closet");
    let mut closet = fq_wasm::api::Closet::open(&path.display().to_string(), master.as_bytes())?;
    let bytes = match closet.dispatch("backup", plan.passphrase.clone(), None, None, None)? {
        fq_wasm::api::Reply::Bytes(b) => b,
        _ => return Err("the backup wasn't bytes".into()),
    };
    drop(closet);
    let name = format!("fashionablyquick-auto-{now_ms}.fqbackup");
    let auto = auto_dir(dir);
    std::fs::create_dir_all(&auto).map_err(|e| e.to_string())?;
    crate::keys::write_file_0600(&auto.join(&name), &bytes)?;
    for (old, _) in list(dir).into_iter().skip(plan.keep.max(1)) {
        let _ = std::fs::remove_file(auto.join(old));
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let mut problems = vec![];
    for t in &plan.targets {
        let label = t["name"].as_str().unwrap_or("storage").to_owned();
        let sent = rt.block_on(send(t, &name, &bytes));
        if let Err(e) = sent {
            problems.push(format!("{label}: {e}"));
        }
    }
    plan.last = now_ms;
    plan.last_result = if problems.is_empty() {
        format!("Saved {name}")
    } else {
        format!("Saved {name}; not sent: {}", problems.join("; "))
    };
    save_plan(dir, master, &plan)?;
    Ok(plan.last_result)
}

async fn send(t: &serde_json::Value, name: &str, bytes: &[u8]) -> Result<(), String> {
    match t["kind"].as_str() {
        Some("sftp") => {
            let target: crate::sftp::Target =
                serde_json::from_value(t.clone()).map_err(|e| e.to_string())?;
            crate::sftp::sftp_put(target, name.to_owned(), B64.encode(bytes)).await
        }
        Some("webdav" | "http") => {
            let url = format!(
                "{}/{}",
                t["url"].as_str().unwrap_or_default().trim_end_matches('/'),
                name
            );
            if !url.starts_with("https://") {
                return Err("use an https:// address".into());
            }
            let mut req = reqwest::Client::new().put(url).body(bytes.to_vec());
            if let Some(tok) = t["token"].as_str().filter(|s| !s.is_empty()) {
                req = req.bearer_auth(tok);
            } else if let Some(u) = t["username"].as_str().filter(|s| !s.is_empty()) {
                req = req.basic_auth(u, t["password"].as_str());
            }
            let r = req.send().await.map_err(|e| e.to_string())?;
            if r.status().is_success() {
                Ok(())
            } else {
                Err(format!("the storage answered {}", r.status()))
            }
        }
        Some("s3") => Err("S3 copies are sent when the app is open".into()),
        _ => Err("unknown storage".into()),
    }
}

/// Android's WorkManager calls this through JNI (`BackupWorker.kt`): the data folder and the
/// master key the worker unwrapped with the Android Keystore.
#[cfg(target_os = "android")]
#[allow(unsafe_code)] // JNI entry points must be unmangled; the body is safe Rust.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_lin8x_fashionablyquick_Native_runDueBackup<'l>(
    mut env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
    dir: jni::objects::JString<'l>,
    key: jni::objects::JByteArray<'l>,
) -> jni::sys::jstring {
    let result = (|| -> Result<String, String> {
        let dir: String = env.get_string(&dir).map_err(|e| e.to_string())?.into();
        let raw = zeroize::Zeroizing::new(env.convert_byte_array(&key).map_err(|e| e.to_string())?);
        let b: [u8; 32] = raw
            .as_slice()
            .try_into()
            .map_err(|_| "a master key is 32 bytes")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        run_due(Path::new(&dir), &SecretKey::from_bytes(b), now)
    })();
    let text = match result {
        Ok(s) => s,
        Err(e) => format!("error: {e}"),
    };
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_due_backup_is_made_kept_and_trimmed() {
        let dir = tempfile::tempdir().unwrap();
        let master = SecretKey::generate().unwrap();
        let path = dir.path().join("closets").join("closet");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        fq_wasm::api::Closet::create(&path.display().to_string(), master.as_bytes(), "Phone")
            .unwrap();
        assert_eq!(run_due(dir.path(), &master, 1).unwrap(), "no plan");
        let plan = Plan {
            every: "daily".into(),
            keep: 2,
            ..Default::default()
        };
        save_plan(dir.path(), &master, &plan).unwrap();
        // The plan isn't readable without the key.
        let raw = std::fs::read(dir.path().join(PLAN)).unwrap();
        assert!(!raw.windows(5).any(|w| w == b"daily"));
        assert!(load_plan(dir.path(), &SecretKey::generate().unwrap()).is_err());
        let day = 86_400_000;
        for i in 0..3 {
            let r = run_due(dir.path(), &master, 10 * day + i * day).unwrap();
            assert!(r.starts_with("Saved"), "{r}");
        }
        assert_eq!(
            run_due(dir.path(), &master, 12 * day + 1000).unwrap(),
            "not due"
        );
        let kept = list(dir.path());
        assert_eq!(kept.len(), 2, "keeps the newest two");
        let backup = std::fs::read(auto_dir(dir.path()).join(&kept[0].0)).unwrap();
        assert!(backup.starts_with(fq_core::backup::MAGIC));
        assert_eq!(
            load_plan(dir.path(), &master).unwrap().unwrap().last,
            12 * day
        );
    }
}

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// `backup_plan_set`: keeps the plan for background backups. Needs the key to be usable without
/// the person (no passphrase or fingerprint lock), or background backups can't open the closet.
#[tauri::command]
pub fn backup_plan_set(app: tauri::AppHandle, plan: Plan) -> Result<(), String> {
    let dir = data_dir(&app)?;
    let key = crate::keys::unattended_key(&dir)?.ok_or("background-needs-unlocked-key")?;
    let b: [u8; 32] = key
        .as_slice()
        .try_into()
        .map_err(|_| "a master key is 32 bytes")?;
    let master = SecretKey::from_bytes(b);
    // Keep the last run when only settings change.
    let last = load_plan(&dir, &master).ok().flatten();
    let plan = Plan {
        last: last.as_ref().map_or(0, |p| p.last),
        last_result: last.map(|p| p.last_result).unwrap_or_default(),
        ..plan
    };
    save_plan(&dir, &master, &plan)
}

/// `backup_plan_clear`: stops background backups from having anything to do.
#[tauri::command]
pub fn backup_plan_clear(app: tauri::AppHandle) -> Result<(), String> {
    clear_plan(&data_dir(&app)?);
    Ok(())
}

/// `backup_auto_list`: background backups on this device, newest first.
#[tauri::command]
pub fn backup_auto_list(app: tauri::AppHandle) -> Result<Vec<(String, u64)>, String> {
    Ok(list(&data_dir(&app)?))
}

/// `backup_auto_read`: one background backup's bytes.
#[tauri::command]
pub fn backup_auto_read(
    app: tauri::AppHandle,
    name: String,
) -> Result<tauri::ipc::Response, String> {
    if name.contains('/') || name.contains('\\') || !name.ends_with(".fqbackup") {
        return Err("invalid name".into());
    }
    std::fs::read(auto_dir(&data_dir(&app)?).join(name))
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
}
