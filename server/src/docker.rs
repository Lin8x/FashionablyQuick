//! A small client for the Docker Engine API over its Unix socket, for the opt-in self-update.
//! It only uses the calls the update needs: inspect, pull, create, start, stop, rename, remove.

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

/// A Docker API failure.
#[derive(Debug, thiserror::Error)]
pub enum DockerError {
    /// The socket isn't there or refused us.
    #[error("can't reach Docker at {0}: {1}")]
    Connect(String, std::io::Error),
    /// HTTP or protocol trouble.
    #[error("Docker API: {0}")]
    Http(String),
    /// Docker answered with an error.
    #[error("Docker said ({0}): {1}")]
    Status(u16, String),
}

/// The Docker daemon at a socket path.
#[derive(Clone, Debug)]
pub struct Docker {
    socket: PathBuf,
}

/// Percent-encodes a query or path value.
pub fn enc(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Docker {
    /// A client for the daemon at `socket`.
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Docker {
            socket: socket.into(),
        }
    }

    /// Whether the socket exists.
    pub fn available(&self) -> bool {
        self.socket.exists()
    }

    /// Sends one request; returns the status and body.
    #[cfg_attr(not(unix), allow(unreachable_code))]
    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Bytes), DockerError> {
        // The Docker socket is a Unix socket; the server image is Linux-only, but the crate also
        // builds (and refuses self-update) elsewhere.
        #[cfg(unix)]
        let stream = tokio::net::UnixStream::connect(&self.socket)
            .await
            .map_err(|e| DockerError::Connect(self.socket.display().to_string(), e))?;
        #[cfg(not(unix))]
        let stream: tokio::net::TcpStream = return Err(DockerError::Connect(
            self.socket.display().to_string(),
            std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "self-update needs a Unix Docker socket",
            ),
        ));
        let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|e| DockerError::Http(e.to_string()))?;
        tokio::spawn(async move {
            let _ = conn.await;
        });
        let data = body.map(|b| b.to_string()).unwrap_or_default();
        let req = Request::builder()
            .method(method)
            // Unversioned: the daemon's own API version (Docker 29 refuses versions before 1.44,
            // older daemons don't know 1.44, and these calls are the same in all of them).
            .uri(path)
            .header("host", "docker")
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(data)))
            .map_err(|e| DockerError::Http(e.to_string()))?;
        let res = sender
            .send_request(req)
            .await
            .map_err(|e| DockerError::Http(e.to_string()))?;
        let status = res.status().as_u16();
        let bytes = res
            .into_body()
            .collect()
            .await
            .map_err(|e| DockerError::Http(e.to_string()))?
            .to_bytes();
        Ok((status, bytes))
    }

    /// A request that must succeed; parses a JSON answer (or `null` when empty).
    pub async fn ok(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, DockerError> {
        let (status, bytes) = self.call(method, path, body).await?;
        if !(200..300).contains(&status) && status != 304 {
            let msg = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|v| v["message"].as_str().map(str::to_owned))
                .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
            return Err(DockerError::Status(status, msg));
        }
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        // Pulls stream one JSON object per line; keep the last and surface any error.
        let mut last = Value::Null;
        for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            let v: Value =
                serde_json::from_slice(line).map_err(|e| DockerError::Http(e.to_string()))?;
            if let Some(e) = v["error"].as_str() {
                return Err(DockerError::Status(status, e.to_owned()));
            }
            last = v;
        }
        Ok(last)
    }

    /// `GET /containers/{id}/json`
    pub async fn inspect(&self, id: &str) -> Result<Value, DockerError> {
        self.ok(Method::GET, &format!("/containers/{}/json", enc(id)), None)
            .await
    }

    /// `GET /images/{name}/json`
    pub async fn image(&self, name: &str) -> Result<Value, DockerError> {
        self.ok(Method::GET, &format!("/images/{}/json", enc(name)), None)
            .await
    }

    /// The registry's current digest for an image reference, without pulling it.
    pub async fn remote_digest(&self, reference: &str) -> Result<String, DockerError> {
        let v = self
            .ok(
                Method::GET,
                &format!("/distribution/{}/json", enc(reference)),
                None,
            )
            .await?;
        v["Descriptor"]["digest"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| DockerError::Http("no digest from the registry".into()))
    }

    /// Pulls an image reference (`repo:tag` or `repo@digest`).
    pub async fn pull(&self, reference: &str) -> Result<(), DockerError> {
        let (repo, tag) = split_reference(reference);
        let path = match tag {
            Some(t) => format!("/images/create?fromImage={}&tag={}", enc(repo), enc(t)),
            None => format!("/images/create?fromImage={}", enc(repo)),
        };
        self.ok(Method::POST, &path, None).await.map(|_| ())
    }
}

/// Splits `registry:5000/repo:tag` into repository and tag (or digest), leaving ports alone.
pub fn split_reference(r: &str) -> (&str, Option<&str>) {
    if let Some((repo, digest)) = r.split_once('@') {
        return (repo, Some(digest));
    }
    match r.rfind(':') {
        Some(i) if !r[i..].contains('/') => (&r[..i], Some(&r[i + 1..])),
        _ => (r, None),
    }
}

/// This process's container ID, from `/proc/self/mountinfo` (Docker mounts the container's
/// `hostname` file from its own directory), falling back to `HOSTNAME`.
pub fn own_container_id() -> Option<String> {
    if let Ok(info) = std::fs::read_to_string("/proc/self/mountinfo")
        && let Some(id) = container_id_in(&info)
    {
        return Some(id);
    }
    std::env::var("HOSTNAME").ok().filter(|h| !h.is_empty())
}

/// Finds `/containers/<64 hex>/` in mountinfo text.
pub fn container_id_in(mountinfo: &str) -> Option<String> {
    mountinfo.lines().find_map(|l| {
        let i = l.find("/containers/")? + "/containers/".len();
        let id = l.get(i..i + 64)?;
        (id.bytes().all(|b| b.is_ascii_hexdigit()) && l[i + 64..].starts_with('/'))
            .then(|| id.to_owned())
    })
}

/// Waits until a container is healthy (or, without a health check, still running after a few
/// seconds). Returns the reason it isn't.
pub async fn wait_healthy(d: &Docker, id: &str, limit: Duration) -> Result<(), String> {
    let start = std::time::Instant::now();
    let mut running_since: Option<std::time::Instant> = None;
    loop {
        let v = d.inspect(id).await.map_err(|e| e.to_string())?;
        let state = &v["State"];
        if state["Running"] != Value::Bool(true) {
            return Err(format!(
                "the new container stopped (exit code {})",
                state["ExitCode"]
            ));
        }
        match state["Health"]["Status"].as_str() {
            Some("healthy") => return Ok(()),
            Some("unhealthy") => return Err("the new container is unhealthy".into()),
            Some(_) => {}
            None => {
                let since = *running_since.get_or_insert_with(std::time::Instant::now);
                if since.elapsed() >= Duration::from_secs(5) {
                    return Ok(());
                }
            }
        }
        if start.elapsed() > limit {
            return Err("the new container didn't become healthy in time".into());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Bind strings that give a container the same mounts as `inspected` (volumes and bind mounts).
pub fn same_mounts(inspected: &Value) -> Vec<String> {
    inspected["Mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let dest = m["Destination"].as_str()?;
            let src = match m["Type"].as_str()? {
                "volume" => m["Name"].as_str()?,
                "bind" => m["Source"].as_str()?,
                _ => return None,
            };
            let ro = if m["RW"] == Value::Bool(false) {
                ":ro"
            } else {
                ""
            };
            Some(format!("{src}:{dest}{ro}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_split_without_breaking_ports() {
        assert_eq!(
            split_reference("ghcr.io/lin8x/fashionablyquick:latest"),
            ("ghcr.io/lin8x/fashionablyquick", Some("latest"))
        );
        assert_eq!(
            split_reference("localhost:5000/fq"),
            ("localhost:5000/fq", None)
        );
        assert_eq!(
            split_reference("localhost:5000/fq:0.2.0"),
            ("localhost:5000/fq", Some("0.2.0"))
        );
        assert_eq!(split_reference("fq@sha256:abc"), ("fq", Some("sha256:abc")));
    }

    #[test]
    fn finds_the_container_id_in_mountinfo() {
        let id = "a".repeat(64);
        let info = format!(
            "1 2 0:1 / / rw - overlay overlay rw\n3 1 8:1 /var/lib/docker/containers/{id}/hostname /etc/hostname rw - ext4 /dev/sda1 rw\n"
        );
        assert_eq!(container_id_in(&info), Some(id));
        assert_eq!(container_id_in("1 2 0:1 / / rw - overlay overlay rw"), None);
    }

    #[test]
    fn mounts_are_copied() {
        let v = serde_json::json!({ "Mounts": [
            { "Type": "volume", "Name": "closet", "Destination": "/data", "RW": true },
            { "Type": "bind", "Source": "/var/run/docker.sock", "Destination": "/var/run/docker.sock", "RW": true },
            { "Type": "bind", "Source": "/srv/cfg", "Destination": "/cfg", "RW": false },
            { "Type": "tmpfs", "Destination": "/tmp" }
        ]});
        assert_eq!(
            same_mounts(&v),
            vec![
                "closet:/data",
                "/var/run/docker.sock:/var/run/docker.sock",
                "/srv/cfg:/cfg:ro"
            ]
        );
    }
}
