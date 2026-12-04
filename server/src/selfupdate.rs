//! Opt-in self-update for Docker installs (`SELF_UPDATE=on` and the Docker socket mounted).
//!
//! **Update now** on the operator page:
//!
//! 1. pulls the container's own image reference (for example `…/fashionablyquick:latest`);
//! 2. if it changed, snapshots the relay database (`relay.sqlite.pre-update`) and stops accepting
//!    writes, so nothing is lost if the update is rolled back;
//! 3. starts a short-lived helper container from the **new** image (`self-update-helper`), with
//!    the same volumes, user and Docker socket, and no network.
//!
//! The helper renames the running container to `<name>-previous`, stops it, creates `<name>` from
//! its exact settings on the new image, and waits for the health check. If the new container
//! doesn't become healthy, it removes it, restores the database snapshot and starts the previous
//! container again. The outcome is written to `self-update.json` in the data folder for the
//! operator page.

use crate::docker::{Docker, DockerError, own_container_id, same_mounts, wait_healthy};
use crate::{AppState, db::now};
use hyper::Method;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// The database snapshot taken before an update.
pub const BACKUP: &str = "relay.sqlite.pre-update";
/// The last update's outcome.
pub const STATUS: &str = "self-update.json";

/// What `Update now` or `Check for updates` found.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The image is current.
    UpToDate,
    /// A newer image exists (check only).
    Available,
    /// The helper is replacing this container.
    Started,
}

/// Why self-update can't run.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// Not turned on, or no socket.
    #[error(
        "Self-update is off. Set SELF_UPDATE=on and mount the Docker socket to update from this page."
    )]
    Off,
    /// Not running in a container we can find.
    #[error("This server can't find its own container.")]
    NoContainer,
    /// Docker refused.
    #[error("{0}")]
    Docker(#[from] DockerError),
    /// Something else.
    #[error("{0}")]
    Other(String),
}

fn docker(s: &AppState) -> Result<Docker, UpdateError> {
    let d = Docker::new(&s.cfg.docker_socket);
    if s.cfg.self_update && d.available() {
        Ok(d)
    } else {
        Err(UpdateError::Off)
    }
}

/// Writes the outcome file.
pub fn write_status(dir: &Path, state: &str, message: &str) {
    let v = json!({ "state": state, "message": message, "at": now() });
    let _ = std::fs::write(dir.join(STATUS), v.to_string());
}

/// Reads the outcome file.
pub fn read_status(dir: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(dir.join(STATUS)).ok()?).ok()
}

async fn me(d: &Docker) -> Result<Value, UpdateError> {
    let id = own_container_id().ok_or(UpdateError::NoContainer)?;
    d.inspect(&id).await.map_err(|e| match e {
        DockerError::Status(404, _) => UpdateError::NoContainer,
        e => UpdateError::Docker(e),
    })
}

/// Asks the registry whether the image this container runs has changed.
pub async fn check(s: &AppState) -> Result<Outcome, UpdateError> {
    let d = docker(s)?;
    let c = me(&d).await?;
    let reference = c["Config"]["Image"].as_str().unwrap_or_default().to_owned();
    let remote = d.remote_digest(&reference).await?;
    let local = d.image(c["Image"].as_str().unwrap_or_default()).await?;
    let current = local["RepoDigests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|r| r.ends_with(&format!("@{remote}")));
    Ok(if current {
        Outcome::UpToDate
    } else {
        Outcome::Available
    })
}

/// Pulls the image and, if it changed, hands over to the helper container.
pub async fn update_now(s: &Arc<AppState>) -> Result<Outcome, UpdateError> {
    let d = docker(s)?;
    let c = me(&d).await?;
    if c["HostConfig"]["AutoRemove"] == Value::Bool(true) {
        return Err(UpdateError::Other(
            "This container was started with --rm, so it couldn't be brought back if the update failed. Update it with your own command instead.".into(),
        ));
    }
    let id = c["Id"].as_str().unwrap_or_default().to_owned();
    let reference = c["Config"]["Image"].as_str().unwrap_or_default().to_owned();
    d.pull(&reference).await?;
    let new_id = d.image(&reference).await?["Id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if new_id.is_empty() || Some(new_id.as_str()) == c["Image"].as_str() {
        return Ok(Outcome::UpToDate);
    }
    // Snapshot the database and stop taking writes.
    s.updating.store(true, Ordering::SeqCst);
    let backup = s.cfg.data_dir.join(BACKUP);
    let snap = s
        .with_db(move |conn| {
            let _ = std::fs::remove_file(&backup);
            conn.execute("VACUUM INTO ?", [backup.display().to_string()])?;
            Ok(())
        })
        .await;
    if let Err(e) = snap {
        s.updating.store(false, Ordering::SeqCst);
        return Err(UpdateError::Other(format!(
            "couldn't snapshot the database: {}",
            e.message
        )));
    }
    let name = c["Name"].as_str().unwrap_or("/fashionablyquick");
    let helper = json!({
        "Image": new_id,
        "Cmd": ["self-update-helper", id],
        "Env": c["Config"]["Env"],
        "User": c["Config"]["User"],
        "Labels": { "io.github.lin8x.fashionablyquick.role": "self-update-helper" },
        "Healthcheck": { "Test": ["NONE"] },
        "HostConfig": {
            "Binds": same_mounts(&c),
            "AutoRemove": true,
            "NetworkMode": "none",
            "GroupAdd": c["HostConfig"]["GroupAdd"],
            "CapDrop": ["ALL"],
            "SecurityOpt": ["no-new-privileges:true"],
            "ReadonlyRootfs": true,
        },
    });
    let started = async {
        let made = d
            .ok(
                Method::POST,
                &format!(
                    "/containers/create?name={}",
                    crate::docker::enc(&format!("{}-updater", name.trim_start_matches('/')))
                ),
                Some(&helper),
            )
            .await?;
        let hid = made["Id"].as_str().unwrap_or_default().to_owned();
        d.ok(Method::POST, &format!("/containers/{hid}/start"), None)
            .await?;
        Ok::<_, DockerError>(())
    }
    .await;
    if let Err(e) = started {
        s.updating.store(false, Ordering::SeqCst);
        return Err(e.into());
    }
    write_status(
        &s.cfg.data_dir,
        "updating",
        "Installing the new version. This page is back in about a minute.",
    );
    Ok(Outcome::Started)
}

/// The settings someone chose for a container: its config minus what came from its image, so the
/// new image's own defaults (environment, health check, entrypoint, labels) apply.
pub fn chosen_config(container: &Value, image: &Value) -> Value {
    let mut out = serde_json::Map::new();
    let Some(c) = container.as_object() else {
        return Value::Object(out);
    };
    for (k, v) in c {
        let from_image = &image[k];
        let kept = match (k.as_str(), v) {
            // A new container gets its own hostname (its ID).
            ("Hostname", _) => continue,
            ("Image", _) => v.clone(),
            ("Env", Value::Array(list)) => {
                let base: Vec<&Value> = from_image
                    .as_array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_default();
                Value::Array(list.iter().filter(|e| !base.contains(e)).cloned().collect())
            }
            ("Labels", Value::Object(map)) => Value::Object(
                map.iter()
                    .filter(|(lk, lv)| from_image.get(lk.as_str()) != Some(lv))
                    .map(|(lk, lv)| (lk.clone(), lv.clone()))
                    .collect(),
            ),
            _ if v == from_image => continue,
            _ => v.clone(),
        };
        out.insert(k.clone(), kept);
    }
    Value::Object(out)
}

/// The create body that reproduces `old` on its image reference (which now names the new image).
/// `old_image` is the inspected image it ran (its defaults aren't carried over).
pub fn recreate_body(old: &Value, old_image: &Value) -> Value {
    let config = chosen_config(&old["Config"], &old_image["Config"]);
    let short = old["Id"]
        .as_str()
        .unwrap_or_default()
        .get(..12)
        .unwrap_or("");
    let mut endpoints = serde_json::Map::new();
    if let (Some((net, ep)), _) = networks(old) {
        endpoints.insert(net, endpoint(ep, short));
    }
    let mut body = config;
    body["HostConfig"] = old["HostConfig"].clone();
    body["NetworkingConfig"] = json!({ "EndpointsConfig": endpoints });
    body
}

/// The container's networks: the one its `NetworkMode` names (joined at creation), then the rest.
type Net = (String, Value);
fn networks(old: &Value) -> (Option<Net>, Vec<Net>) {
    let mut all: Vec<Net> = old["NetworkSettings"]["Networks"]
        .as_object()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mode = old["HostConfig"]["NetworkMode"].as_str().unwrap_or("");
    let i = all.iter().position(|(n, _)| n == mode).unwrap_or(0);
    if all.is_empty() {
        return (None, all);
    }
    let first = all.remove(i);
    (Some(first), all)
}

fn endpoint(ep: Value, short_id: &str) -> Value {
    let aliases: Vec<Value> = ep["Aliases"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a.as_str() != Some(short_id))
        .cloned()
        .collect();
    json!({ "Aliases": aliases, "IPAMConfig": ep["IPAMConfig"], "Links": ep["Links"], "DriverOpts": ep["DriverOpts"] })
}

/// The helper: replaces container `old_id` with one on the new image, or rolls back.
pub async fn run_helper(
    d: &Docker,
    old_id: &str,
    data_dir: &Path,
    health_limit: Duration,
) -> Result<(), String> {
    let old = d.inspect(old_id).await.map_err(|e| e.to_string())?;
    let old_image = d
        .image(old["Image"].as_str().unwrap_or_default())
        .await
        .unwrap_or(Value::Null);
    let name = old["Name"]
        .as_str()
        .unwrap_or_default()
        .trim_start_matches('/')
        .to_owned();
    let previous = format!("{name}-previous");
    let call = |m: Method, p: String| async move { d.ok(m, &p, None).await.map(|_| ()) };
    call(
        Method::POST,
        format!(
            "/containers/{old_id}/rename?name={}",
            crate::docker::enc(&previous)
        ),
    )
    .await
    .map_err(|e| e.to_string())?;
    let _ = call(Method::POST, format!("/containers/{old_id}/stop?t=30")).await;

    let attempt = async {
        let made = d
            .ok(
                Method::POST,
                &format!("/containers/create?name={}", crate::docker::enc(&name)),
                Some(&recreate_body(&old, &old_image)),
            )
            .await
            .map_err(|e| (None, e.to_string()))?;
        let new_id = made["Id"].as_str().unwrap_or_default().to_owned();
        // Further networks are connected after creation.
        let short = old_id.get(..12).unwrap_or(old_id);
        for (net, ep) in networks(&old).1 {
            let body = json!({ "Container": new_id, "EndpointConfig": endpoint(ep, short) });
            if let Err(e) = d
                .ok(
                    Method::POST,
                    &format!("/networks/{}/connect", crate::docker::enc(&net)),
                    Some(&body),
                )
                .await
            {
                return Err((Some(new_id), e.to_string()));
            }
        }
        if let Err(e) = call(Method::POST, format!("/containers/{new_id}/start")).await {
            return Err((Some(new_id), e.to_string()));
        }
        match wait_healthy(d, &new_id, health_limit).await {
            Ok(()) => Ok::<String, (Option<String>, String)>(new_id),
            Err(e) => Err((Some(new_id), e)),
        }
    }
    .await;
    match attempt {
        Ok(_) => {
            let _ = call(Method::DELETE, format!("/containers/{old_id}?force=true")).await;
            write_status(data_dir, "done", "Updated.");
            Ok(())
        }
        Err((new_id, reason)) => {
            if let Some(n) = new_id {
                let _ = call(Method::DELETE, format!("/containers/{n}?force=true")).await;
            }
            restore_database(data_dir);
            let _ = call(
                Method::POST,
                format!(
                    "/containers/{old_id}/rename?name={}",
                    crate::docker::enc(&name)
                ),
            )
            .await;
            let back = call(Method::POST, format!("/containers/{old_id}/start")).await;
            let msg = match back {
                Ok(()) => format!(
                    "The update didn't work ({reason}), so the previous version is running again."
                ),
                Err(e) => format!(
                    "The update didn't work ({reason}) and the previous container didn't start again ({e}). Start it with your usual command."
                ),
            };
            write_status(data_dir, "rolled-back", &msg);
            Err(msg)
        }
    }
}

/// Puts the pre-update database snapshot back (the new version may have migrated it).
pub fn restore_database(dir: &Path) {
    let backup: PathBuf = dir.join(BACKUP);
    if backup.exists() {
        let db = dir.join("relay.sqlite");
        let _ = std::fs::remove_file(dir.join("relay.sqlite-wal"));
        let _ = std::fs::remove_file(dir.join("relay.sqlite-shm"));
        let _ = std::fs::copy(&backup, &db);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use axum::extract::{Path as P, Query, State as S};
    use axum::{
        Json, Router,
        routing::{delete, get, post},
    };
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Just enough of the Docker API to run the helper against.
    #[derive(Default)]
    struct Fake {
        containers: HashMap<String, Value>,
        calls: Vec<String>,
        /// Whether newly created containers become healthy.
        healthy: bool,
        n: u32,
    }
    type F = Arc<Mutex<Fake>>;

    fn find(f: &Fake, key: &str) -> Option<String> {
        f.containers
            .iter()
            .find(|(id, c)| *id == key || c["Name"] == format!("/{key}"))
            .map(|(id, _)| id.clone())
    }

    async fn fake_docker(dir: &Path, fake: F) -> Docker {
        let sock = dir.join("docker.sock");
        let listener = tokio::net::UnixListener::bind(&sock).unwrap();
        let app = Router::new()
            .route("/containers/{id}/json", get(|S(f): S<F>, P(id): P<String>| async move {
                let f = f.lock().unwrap();
                match find(&f, &id) {
                    Some(k) => Ok(Json(f.containers[&k].clone())),
                    None => Err(axum::http::StatusCode::NOT_FOUND),
                }
            }))
            .route("/containers/create", post(|S(f): S<F>, Query(q): Query<HashMap<String, String>>, Json(body): Json<Value>| async move {
                let mut f = f.lock().unwrap();
                f.n += 1;
                let id = format!("{:064x}", 1000 + f.n);
                f.calls.push(format!("create {} {}", q["name"], body["Image"].as_str().unwrap_or("")));
                let mut c = json!({ "Id": id, "Name": format!("/{}", q["name"]), "State": { "Running": false } });
                c["Config"] = body.clone();
                f.containers.insert(id.clone(), c);
                Json(json!({ "Id": id }))
            }))
            .route("/containers/{id}/{action}", post(|S(f): S<F>, P((id, action)): P<(String, String)>, Query(q): Query<HashMap<String, String>>| async move {
                let mut f = f.lock().unwrap();
                let k = find(&f, &id).ok_or(axum::http::StatusCode::NOT_FOUND)?;
                let name = f.containers[&k]["Name"].as_str().unwrap().to_owned();
                f.calls.push(format!("{action} {name}"));
                let healthy = f.healthy;
                let c = f.containers.get_mut(&k).unwrap();
                match action.as_str() {
                    "rename" => c["Name"] = json!(format!("/{}", q["name"])),
                    "stop" => c["State"] = json!({ "Running": false }),
                    "start" => {
                        let fresh = c["Config"]["Image"].is_string() && c.get("HostConfigOriginal").is_none() && c["Id"].as_str().unwrap().starts_with("0000");
                        c["State"] = if fresh {
                            json!({ "Running": true, "Health": { "Status": if healthy { "healthy" } else { "unhealthy" } } })
                        } else {
                            json!({ "Running": true, "Health": { "Status": "healthy" } })
                        };
                    }
                    _ => {}
                }
                Ok::<_, axum::http::StatusCode>(axum::http::StatusCode::NO_CONTENT)
            }))
            .route("/containers/{id}", delete(|S(f): S<F>, P(id): P<String>| async move {
                let mut f = f.lock().unwrap();
                if let Some(k) = find(&f, &id) {
                    let name = f.containers[&k]["Name"].as_str().unwrap().to_owned();
                    f.calls.push(format!("remove {name}"));
                    f.containers.remove(&k);
                }
                axum::http::StatusCode::NO_CONTENT
            }))
            .route("/networks/{n}/connect", post(|S(f): S<F>, P(n): P<String>| async move {
                f.lock().unwrap().calls.push(format!("connect {n}"));
                axum::http::StatusCode::OK
            }))
            .with_state(fake);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Docker::new(sock)
    }

    fn running(f: &F) {
        let old = json!({
            "Id": format!("{:064x}", 0xabcdef_u64) .replacen("0000", "aaaa", 1),
            "Name": "/fashionablyquick",
            "Image": "sha256:old",
            "Config": { "Image": "ghcr.io/lin8x/fashionablyquick:latest", "Hostname": "aaaa00000000", "Env": ["DATA_DIR=/data"] },
            "HostConfig": { "Binds": ["closet:/data"], "RestartPolicy": { "Name": "unless-stopped" }, "NetworkMode": "proxy" },
            "HostConfigOriginal": true,
            "State": { "Running": true },
            "NetworkSettings": { "Networks": {
                "proxy": { "Aliases": ["fashionablyquick", "aaaa00000000"] },
                "backend": { "Aliases": [] }
            }}
        });
        f.lock()
            .unwrap()
            .containers
            .insert(old["Id"].as_str().unwrap().to_owned(), old);
    }

    #[test]
    fn only_chosen_settings_are_carried_over() {
        let image = json!({ "Env": ["PATH=/bin", "PORT=3000"], "Healthcheck": { "Test": ["CMD", "x"] }, "Entrypoint": ["/app/server"], "User": "1000:1000", "Labels": { "org.opencontainers.image.version": "0.2.0" } });
        let container = json!({
            "Hostname": "abc", "Image": "fq:latest",
            "Env": ["PATH=/bin", "PORT=3000", "ADMIN_PASSWORD=x", "SELF_UPDATE=on"],
            "Healthcheck": { "Test": ["CMD", "x"] }, "Entrypoint": ["/app/server"], "User": "99:100",
            "Labels": { "org.opencontainers.image.version": "0.2.0", "com.docker.compose.project": "fq" }
        });
        assert_eq!(
            chosen_config(&container, &image),
            json!({ "Image": "fq:latest", "Env": ["ADMIN_PASSWORD=x", "SELF_UPDATE=on"], "User": "99:100", "Labels": { "com.docker.compose.project": "fq" } })
        );
    }

    #[tokio::test]
    async fn the_helper_replaces_the_container_on_the_new_image() {
        let dir = tempfile::tempdir().unwrap();
        let f: F = Arc::new(Mutex::new(Fake {
            healthy: true,
            ..Default::default()
        }));
        running(&f);
        let d = fake_docker(dir.path(), f.clone()).await;
        let old_id = f.lock().unwrap().containers.keys().next().unwrap().clone();
        run_helper(&d, &old_id, dir.path(), Duration::from_secs(5))
            .await
            .unwrap();
        let f = f.lock().unwrap();
        assert_eq!(
            f.calls,
            vec![
                "rename /fashionablyquick",
                "stop /fashionablyquick-previous",
                "create fashionablyquick ghcr.io/lin8x/fashionablyquick:latest",
                "connect backend",
                "start /fashionablyquick",
                "remove /fashionablyquick-previous",
            ]
        );
        let new = f.containers.values().next().unwrap();
        assert!(
            new["Config"].get("Hostname").is_none(),
            "gets its own hostname"
        );
        assert_eq!(
            new["Config"]["HostConfig"]["Binds"],
            json!(["closet:/data"])
        );
        assert_eq!(
            new["Config"]["NetworkingConfig"]["EndpointsConfig"]["proxy"]["Aliases"],
            json!(["fashionablyquick"]),
            "keeps aliases, drops the old ID"
        );
        assert_eq!(read_status(dir.path()).unwrap()["state"], "done");
    }

    #[tokio::test]
    async fn an_unhealthy_update_rolls_back_with_the_database() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("relay.sqlite"),
            b"migrated by the new version",
        )
        .unwrap();
        std::fs::write(dir.path().join("relay.sqlite-wal"), b"wal").unwrap();
        std::fs::write(dir.path().join(BACKUP), b"before the update").unwrap();
        let f: F = Arc::new(Mutex::new(Fake {
            healthy: false,
            ..Default::default()
        }));
        running(&f);
        let d = fake_docker(dir.path(), f.clone()).await;
        let old_id = f.lock().unwrap().containers.keys().next().unwrap().clone();
        let err = run_helper(&d, &old_id, dir.path(), Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(err.contains("previous version is running again"), "{err}");
        let f = f.lock().unwrap();
        assert_eq!(
            &f.calls[f.calls.len() - 3..],
            [
                "remove /fashionablyquick",
                "rename /fashionablyquick-previous",
                "start /fashionablyquick"
            ]
        );
        assert_eq!(f.containers.len(), 1);
        assert_eq!(f.containers[&old_id]["Name"], "/fashionablyquick");
        assert_eq!(
            std::fs::read(dir.path().join("relay.sqlite")).unwrap(),
            b"before the update"
        );
        assert!(!dir.path().join("relay.sqlite-wal").exists());
        assert_eq!(read_status(dir.path()).unwrap()["state"], "rolled-back");
    }
}
