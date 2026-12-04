//! SFTP backup target (native apps only: browsers can't open SSH connections).
//!
//! Backups are already encrypted (FQB1) before they get here; SFTP only carries them. The server's
//! host key is pinned: the first **Test** shows its SHA-256 fingerprint for the person to compare
//! and keep, and later uploads refuse a server whose key differs. Passwords and private keys are
//! kept by the app's encrypted settings store, never in plain files. Uses russh (pure-Rust SSH)
//! and russh-sftp.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use russh::client;
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Where to put backups.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// Host name or address.
    pub host: String,
    /// Port (22 unless set).
    #[serde(default)]
    pub port: Option<u16>,
    /// User name.
    pub user: String,
    /// Password, or the private key's passphrase when a key is given.
    #[serde(default)]
    pub password: Option<String>,
    /// OpenSSH or PuTTY private key.
    #[serde(default)]
    pub key: Option<String>,
    /// Folder on the server (created if missing).
    #[serde(default)]
    pub dir: String,
    /// The pinned host key fingerprint (`SHA256:...`).
    #[serde(default)]
    pub host_key: Option<String>,
}

/// What a test found.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tested {
    /// The server's host key fingerprint.
    pub host_key: String,
}

struct Pinned {
    expected: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Pinned {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = key.public_key().fingerprint(HashAlg::Sha256).to_string();
        if let Ok(mut s) = self.seen.lock() {
            *s = Some(fp.clone());
        }
        // Without a pinned key (the first test) any key is accepted so it can be shown; uploads
        // always have one.
        Ok(self.expected.as_ref().is_none_or(|e| *e == fp))
    }
}

/// Joins the folder and file name with `/`.
pub fn remote_path(dir: &str, name: &str) -> String {
    let dir = dir.trim().trim_end_matches('/');
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

async fn session(
    t: &Target,
    require_pin: bool,
) -> Result<(russh_sftp::client::SftpSession, String), String> {
    if require_pin && t.host_key.as_deref().unwrap_or("").is_empty() {
        return Err("Test the connection first to check and keep the server's key.".into());
    }
    let seen = Arc::new(Mutex::new(None));
    let handler = Pinned {
        expected: t.host_key.clone().filter(|k| !k.is_empty()),
        seen: seen.clone(),
    };
    let config = Arc::new(client::Config {
        inactivity_timeout: Some(std::time::Duration::from_secs(60)),
        ..Default::default()
    });
    let addr = (t.host.as_str(), t.port.unwrap_or(22));
    let mut s = client::connect(config, addr, handler).await.map_err(|e| {
        let found = seen.lock().ok().and_then(|s| s.clone());
        match (found, &t.host_key) {
            (Some(f), Some(p)) if !p.is_empty() && f != *p => format!(
                "The server's key changed ({f}, kept {p}). If you didn't change the server, someone may be in between. Nothing was sent."
            ),
            _ => format!("Couldn't connect: {e}"),
        }
    })?;
    let host_key = seen.lock().ok().and_then(|s| s.clone()).unwrap_or_default();
    let ok = match &t.key {
        Some(k) if !k.trim().is_empty() => {
            let key = decode_secret_key(k, t.password.as_deref())
                .map_err(|e| format!("That private key can't be read: {e}"))?;
            let hash = s.best_supported_rsa_hash().await.ok().flatten().flatten();
            s.authenticate_publickey(&t.user, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
                .await
                .map_err(|e| e.to_string())?
                .success()
        }
        _ => s
            .authenticate_password(&t.user, t.password.clone().unwrap_or_default())
            .await
            .map_err(|e| e.to_string())?
            .success(),
    };
    if !ok {
        return Err("The server didn't accept that user name and password or key.".into());
    }
    let ch = s.channel_open_session().await.map_err(|e| e.to_string())?;
    ch.request_subsystem(true, "sftp")
        .await
        .map_err(|e| e.to_string())?;
    let sftp = russh_sftp::client::SftpSession::new(ch.into_stream())
        .await
        .map_err(|e| format!("The server has no SFTP: {e}"))?;
    Ok((sftp, host_key))
}

async fn ensure_dir(sftp: &russh_sftp::client::SftpSession, dir: &str) -> Result<(), String> {
    let dir = dir.trim().trim_end_matches('/');
    if dir.is_empty() {
        return Ok(());
    }
    let mut path = String::new();
    for part in dir.split('/') {
        if part.is_empty() {
            path.push('/');
            continue;
        }
        if !path.is_empty() && !path.ends_with('/') {
            path.push('/');
        }
        path.push_str(part);
        if !sftp.try_exists(path.clone()).await.unwrap_or(false) {
            sftp.create_dir(path.clone())
                .await
                .map_err(|e| format!("Couldn't create {path}: {e}"))?;
        }
    }
    Ok(())
}

/// `sftp_test`: connects, signs in, writes and removes a small file, and returns the host key
/// fingerprint to show and keep.
#[tauri::command]
pub async fn sftp_test(target: Target) -> Result<Tested, String> {
    let (sftp, host_key) = session(&target, false).await?;
    ensure_dir(&sftp, &target.dir).await?;
    let probe = remote_path(&target.dir, ".fashionablyquick-test");
    write_file(
        &sftp,
        &probe,
        b"FashionablyQuick connection test. You can delete this file.\n",
    )
    .await?;
    let _ = sftp.remove_file(probe).await;
    Ok(Tested { host_key })
}

async fn write_file(
    sftp: &russh_sftp::client::SftpSession,
    path: &str,
    data: &[u8],
) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    let mut f = sftp
        .create(path.to_owned())
        .await
        .map_err(|e| format!("Couldn't write there: {e}"))?;
    f.write_all(data).await.map_err(|e| e.to_string())?;
    f.shutdown().await.map_err(|e| e.to_string())
}

/// `sftp_put`: uploads a backup (written to a temporary name, then renamed).
#[tauri::command]
pub async fn sftp_put(target: Target, name: String, bytes: String) -> Result<(), String> {
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return Err("invalid file name".into());
    }
    let data = B64.decode(bytes).map_err(|e| e.to_string())?;
    let (sftp, _) = session(&target, true).await?;
    ensure_dir(&sftp, &target.dir).await?;
    let path = remote_path(&target.dir, &name);
    let part = format!("{path}.part");
    write_file(&sftp, &part, &data).await?;
    let _ = sftp.remove_file(path.clone()).await;
    sftp.rename(part, path).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_join_cleanly() {
        assert_eq!(remote_path("", "a.fqbackup"), "a.fqbackup");
        assert_eq!(remote_path("backups/", "a.fqbackup"), "backups/a.fqbackup");
        assert_eq!(remote_path("/srv/fq", "a.fqbackup"), "/srv/fq/a.fqbackup");
    }

    /// Against a real server: `FQ_SFTP_TEST=host:port:user:password cargo test -p fashionablyquick sftp -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn uploads_to_a_real_server_and_pins_its_key() {
        let spec = std::env::var("FQ_SFTP_TEST").expect("FQ_SFTP_TEST=host:port:user:password");
        let p: Vec<&str> = spec.splitn(4, ':').collect();
        let mut t = Target {
            host: p[0].into(),
            port: p[1].parse().ok(),
            user: p[2].into(),
            password: Some(p[3].into()),
            key: None,
            dir: "upload/fq-test".into(),
            host_key: None,
        };
        // Uploads need a pinned key.
        assert!(
            sftp_put(t.clone(), "x.fqbackup".into(), B64.encode(b"x"))
                .await
                .is_err()
        );
        let tested = sftp_test(t.clone()).await.unwrap();
        assert!(
            tested.host_key.starts_with("SHA256:"),
            "{}",
            tested.host_key
        );
        t.host_key = Some(tested.host_key);
        sftp_put(
            t.clone(),
            "backup.fqbackup".into(),
            B64.encode(b"FQB1 encrypted"),
        )
        .await
        .unwrap();
        sftp_put(
            t.clone(),
            "backup.fqbackup".into(),
            B64.encode(b"FQB1 again"),
        )
        .await
        .unwrap();
        // A different pinned key is refused.
        t.host_key = Some("SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into());
        let e = sftp_put(t, "y.fqbackup".into(), B64.encode(b"y"))
            .await
            .unwrap_err();
        assert!(e.contains("key changed"), "{e}");
    }
}
