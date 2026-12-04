//! FashionablyQuick for Windows, macOS, Linux and Android: a Tauri 2 window around the same React
//! UI as the web app, with the core running natively instead of in WebAssembly.
//!
//! The UI talks to the core through one command, `core`, with the same operations as the web
//! app's worker (`web/src/core/worker.ts`), so every screen works unchanged. Closets are stored
//! in the app's data folder, encrypted as in the browser. The master key goes to the operating
//! system's keystore (Keychain, Credential Manager, Secret Service), or, with a passphrase lock,
//! to a passphrase-sealed file (Argon2id; see docs/encryption.md).
//!
//! Closing the window quits the app. There's no tray icon and no background service.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use fq_wasm::api::{self, Reply};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use tauri::ipc::Response;

#[cfg(target_os = "android")]
pub mod android;
pub mod backup_job;
pub mod install;
pub mod keys;
pub mod mobile;
pub mod sftp;
pub mod unlock;
pub mod update;

/// The open closet, if any.
#[derive(Default)]
pub struct Core {
    closet: Mutex<Option<api::Closet>>,
}

/// Tags the first byte of a `core` answer so the UI knows how to read the rest.
mod tag {
    pub const TEXT: u8 = 0;
    pub const BYTES: u8 = 1;
    pub const JSON: u8 = 2;
    pub const TRUE: u8 = 3;
    pub const FALSE: u8 = 4;
    pub const NULL: u8 = 5;
}

fn answer(t: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 1);
    out.push(t);
    out.extend_from_slice(body);
    out
}

fn reply(r: Reply) -> Vec<u8> {
    match r {
        Reply::Text(s) => answer(tag::TEXT, s.as_bytes()),
        Reply::Bytes(b) => answer(tag::BYTES, &b),
        Reply::Bool(true) => answer(tag::TRUE, &[]),
        Reply::Bool(false) => answer(tag::FALSE, &[]),
        Reply::Null => answer(tag::NULL, &[]),
    }
}

/// An argument: a string, a number, or bytes sent as `{"$b": "<base64>"}`.
fn bytes(v: Option<&Value>) -> Result<Vec<u8>, String> {
    match v.and_then(|v| v.get("$b")).and_then(Value::as_str) {
        Some(b) => B64.decode(b).map_err(|e| e.to_string()),
        None => Err("expected bytes".into()),
    }
}
fn opt_bytes(v: Option<&Value>) -> Result<Option<Vec<u8>>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        some => bytes(some).map(Some),
    }
}
fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_owned)
}
fn num(v: Option<&Value>) -> u32 {
    v.and_then(Value::as_u64).unwrap_or(0) as u32
}

/// A closet name the UI may use (no path separators or dots).
pub fn valid_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid closet name".into());
    }
    Ok(())
}

/// Where closets live: `<app data>/closets/<name>`. Names come from the UI ("closet").
fn closet_dir(app: &tauri::AppHandle, name: &str) -> Result<PathBuf, String> {
    valid_name(name)?;
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("closets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// Runs one core operation (the same set as the web worker's). The answer's first byte says
/// what follows (text, bytes, JSON, true, false or null).
pub fn run_op(
    core: &Core,
    dir: impl Fn(&str) -> Result<PathBuf, String>,
    op: &str,
    args: &[Value],
) -> Result<Vec<u8>, String> {
    let a = |i: usize| args.get(i);
    let path = |i: usize| -> Result<String, String> {
        Ok(dir(&text(a(i)).unwrap_or_default())?.display().to_string())
    };
    let mut closet = core.closet.lock().map_err(|_| "core lock")?;
    Ok(match op {
        "version" => answer(tag::TEXT, fq_core::VERSION.as_bytes()),
        "newMaster" => answer(tag::BYTES, &api::new_master()?),
        "wrapMaster" => answer(
            tag::BYTES,
            &api::wrap_master(&bytes(a(0))?, &text(a(1)).unwrap_or_default())?,
        ),
        "unwrapMaster" => answer(
            tag::BYTES,
            &api::unwrap_master(&bytes(a(0))?, &text(a(1)).unwrap_or_default())?,
        ),
        "strength" => answer(
            tag::JSON,
            api::strength(&text(a(0)).unwrap_or_default())?.as_bytes(),
        ),
        "palette" => answer(
            tag::JSON,
            api::palette(&bytes(a(0))?, num(a(1)), num(a(2)))?.as_bytes(),
        ),
        "pendingIdentity" => answer(tag::JSON, api::pending_identity(&bytes(a(0))?)?.as_bytes()),
        "signPending" => answer(
            tag::BYTES,
            &api::sign_pending(
                &bytes(a(0))?,
                &bytes(a(1))?,
                &text(a(2)).unwrap_or_default(),
            )?,
        ),
        "create" => {
            *closet = Some(api::Closet::create(
                &path(0)?,
                &bytes(a(1))?,
                &text(a(2)).unwrap_or_default(),
            )?);
            answer(tag::TRUE, &[])
        }
        "open" => {
            *closet = Some(api::Closet::open(&path(0)?, &bytes(a(1))?)?);
            answer(tag::TRUE, &[])
        }
        "join" => {
            *closet = Some(api::Closet::join(
                &path(0)?,
                &bytes(a(1))?,
                &bytes(a(2))?,
                &bytes(a(3))?,
                &bytes(a(4))?,
            )?);
            answer(tag::TRUE, &[])
        }
        "close" => {
            *closet = None;
            answer(tag::TRUE, &[])
        }
        "call" => {
            let c = closet.as_mut().ok_or("No closet is open.")?;
            let method = text(a(0)).unwrap_or_default();
            reply(c.dispatch(
                &method,
                text(a(1)),
                text(a(2)),
                text(a(3)),
                opt_bytes(a(4))?,
            )?)
        }
        other => return Err(format!("Unknown operation {other}")),
    })
}

#[tauri::command]
async fn core(app: tauri::AppHandle, op: String, args: Vec<Value>) -> Result<Response, String> {
    // Off the main thread: Argon2id and big photos take a moment.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Core>();
        run_op(&state, |n| closet_dir(&app, n), &op, &args).map(Response::new)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Self-test: after the UI loads, drive the native core through the real webview and IPC (never
/// the keystore), report and quit. Desktop: `FQ_SELF_TEST=1` (use a throwaway `XDG_DATA_HOME`),
/// prints the result. Debug builds also start it when `<app data>/fq-self-test` exists (Android,
/// through `adb shell run-as`) and write the result to `<app data>/self-test-result.txt`.
const SELF_TEST: &str = r#"(async () => {
  const inv = window.__TAURI_INTERNALS__.invoke;
  const b64 = (u) => btoa(String.fromCharCode(...u));
  const run = async (op, args) => new Uint8Array(await inv("core", { op, args }));
  try {
    const ui = await new Promise((ok) => { const t0 = Date.now(); const tick = () => { const b = document.querySelector("button"); if (b || Date.now() - t0 > 15000) ok(b ? b.textContent : ""); else setTimeout(tick, 100); }; tick(); });
    const version = new TextDecoder().decode((await run("version", [])).subarray(1));
    const master = (await run("newMaster", [])).subarray(1);
    await run("create", ["selftest", { $b: b64(master) }, "Self test"]);
    const items = new TextDecoder().decode((await run("call", ["items"])).subarray(1));
    let keystore = "skipped";
    if (__KEYSTORE__) {
      await inv("key_store", { bytes: b64(master), sealed: false });
      const k = await inv("key_load");
      if (k.kind !== "keystore" || k.key !== b64(master)) throw new Error("keystore round trip: " + JSON.stringify(k.kind));
      keystore = "round-trip";
    }
    await inv("self_test_done", { ok: true, detail: `ui=${ui.trim()} version=${version} master=${master.length} items=${items} keystore=${keystore}` });
  } catch (e) {
    await inv("self_test_done", { ok: false, detail: String(e) });
  }
})();"#;

static SELF_TESTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn self_test_requested(app: &tauri::AppHandle) -> bool {
    std::env::var("FQ_SELF_TEST").as_deref() == Ok("1")
        || (cfg!(debug_assertions)
            && app
                .path()
                .app_data_dir()
                .is_ok_and(|d| d.join("fq-self-test").exists()))
}

#[tauri::command]
fn self_test_done(app: tauri::AppHandle, ok: bool, detail: String) {
    if !SELF_TESTING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let line = format!(
        "self-test {}: {detail}",
        if ok { "passed" } else { "FAILED" }
    );
    println!("{line}");
    if let Ok(d) = app.path().app_data_dir() {
        let _ = std::fs::write(d.join("self-test-result.txt"), &line);
        let _ = std::fs::remove_file(d.join("fq-self-test"));
    }
    app.exit(if ok { 0 } else { 1 });
}

#[cfg(target_os = "android")]
fn mobile_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    android::plugin()
}
#[cfg(not(target_os = "android"))]
fn mobile_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("fq").build()
}

/// Starts the app.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            SELF_TESTING.store(
                self_test_requested(app.handle()),
                std::sync::atomic::Ordering::SeqCst,
            );
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if SELF_TESTING.load(std::sync::atomic::Ordering::SeqCst)
                && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
            {
                // The keystore round trip runs only on Android (a test install), never against a
                // desktop's real keyring.
                let script = SELF_TEST.replace(
                    "__KEYSTORE__",
                    if cfg!(target_os = "android") {
                        "true"
                    } else {
                        "false"
                    },
                );
                let _ = webview.eval(&script);
            }
        })
        .plugin(tauri_plugin_notification::init())
        .plugin(mobile_plugin())
        .manage(Core::default())
        .invoke_handler(tauri::generate_handler![
            core,
            keys::key_load,
            keys::key_store,
            keys::key_forget,
            keys::biometric_available,
            install::install_info,
            update::update_check,
            update::update_install,
            update::release_fingerprint,
            sftp::sftp_test,
            sftp::sftp_put,
            backup_job::backup_plan_set,
            mobile::push_register,
            mobile::push_unregister,
            mobile::backup_schedule,
            mobile::open_app,
            mobile::debug_install_apk,
            backup_job::backup_plan_clear,
            backup_job::backup_auto_list,
            backup_job::backup_auto_read,
            self_test_done
        ])
        .run(tauri::generate_context!())
        .expect("FashionablyQuick couldn't start");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(v: &[u8]) -> Value {
        serde_json::json!({ "$b": B64.encode(v) })
    }
    fn body(r: Vec<u8>) -> Vec<u8> {
        r
    }

    #[test]
    fn a_closet_works_through_the_native_core() {
        let tmp = tempfile::tempdir().unwrap();
        let core = Core::default();
        let dir = |n: &str| Ok(tmp.path().join(n));
        let run = |op: &str, args: &[Value]| body(run_op(&core, dir, op, args).unwrap());
        let master = run("newMaster", &[]);
        assert_eq!(master[0], tag::BYTES);
        let master = &master[1..];
        assert_eq!(master.len(), 32);
        assert_eq!(
            run(
                "create",
                &[Value::from("closet"), b(master), Value::from("Laptop")]
            )[0],
            tag::TRUE
        );
        let item = serde_json::to_string(&fq_core::domain::Item::new("Linen shirt")).unwrap();
        let saved = run("call", &[Value::from("putItem"), Value::from(item)]);
        assert_eq!(saved[0], tag::TEXT);
        let items = run("call", &[Value::from("items")]);
        assert!(String::from_utf8_lossy(&items[1..]).contains("Linen shirt"));
        // Close and reopen from disk.
        run("close", &[]);
        assert!(run_op(&core, dir, "call", &[Value::from("items")]).is_err());
        run("open", &[Value::from("closet"), b(master)]);
        assert!(
            String::from_utf8_lossy(&run("call", &[Value::from("items")])[1..])
                .contains("Linen shirt")
        );
        // Wrong names never leave the closets folder.
        assert!(valid_name("../etc").is_err() && valid_name("closet").is_ok());
        let strength = run("strength", &[Value::from("correct horse battery staple")]);
        assert_eq!(strength[0], tag::JSON);
    }
}
