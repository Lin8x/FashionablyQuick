//! Settings from environment variables.
//!
//! The 0.1.0 variables keep working: `DATA_DIR`, `HOST`, `PORT`, `ADMIN_USERNAME`,
//! `ADMIN_PASSWORD`, `APP_ORIGIN` and `DEPLOYMENT_MODE`. The admin account is the *server
//! operator*: it manages invites, quotas and devices, and cannot read anyone's closet.

use std::net::IpAddr;
use std::path::PathBuf;

/// Where the server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// On this computer only (the default). Plain HTTP on loopback is fine.
    Local,
    /// Behind an HTTPS reverse proxy at `APP_ORIGIN`.
    PrivateWeb,
}

/// Server settings.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where everything is stored (`/data` in the container).
    pub data_dir: PathBuf,
    /// Address to listen on.
    pub host: IpAddr,
    /// Port to listen on.
    pub port: u16,
    /// Deployment mode.
    pub mode: Mode,
    /// Exact public origin (`https://closet.example.com`), required in private-web mode.
    pub origin: Option<String>,
    /// First-boot operator username.
    pub admin_username: String,
    /// First-boot operator password. Never overwrites an existing operator account.
    pub admin_password: String,
    /// The built web app to serve.
    pub web_dir: PathBuf,
    /// Serve Prometheus metrics at `/metrics`.
    pub metrics: bool,
    /// Proxies whose `X-Forwarded-For` header is trusted for rate limiting.
    pub trusted_proxies: Vec<IpAddr>,
    /// Storage allowed per closet unless an invite says otherwise, in bytes.
    pub default_quota: u64,
    /// Largest single upload, in bytes.
    pub max_upload: usize,
    /// Send empty Web Push wake-ups to devices that asked for them.
    pub push: bool,
    /// Push hosts allowed besides the browsers' own services (for UnifiedPush distributors such
    /// as a self-hosted ntfy). A leading dot allows subdomains.
    pub push_hosts: Vec<String>,
    /// Allow plain-HTTP push endpoints (tests only; not settable from the environment).
    pub push_allow_http: bool,
    /// Let the operator update the container from the operator page (needs the Docker socket).
    pub self_update: bool,
    /// Where the Docker socket is mounted.
    pub docker_socket: PathBuf,
}

/// A setting that can't be used.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ConfigError(pub String);

fn var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

impl Config {
    /// Reads the environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_vars(var)
    }

    /// Reads settings from any source (tests).
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let mode = match get("DEPLOYMENT_MODE").as_deref() {
            None | Some("local") => Mode::Local,
            Some("private-web") => Mode::PrivateWeb,
            Some(other) => {
                return Err(ConfigError(format!(
                    "DEPLOYMENT_MODE must be local or private-web, not {other}"
                )));
            }
        };
        let origin = get("APP_ORIGIN");
        if mode == Mode::PrivateWeb {
            let o = origin.as_deref().unwrap_or("");
            let host = o.strip_prefix("https://").unwrap_or("");
            if host.is_empty()
                || host.contains('/')
                || host.contains('?')
                || host.contains('#')
                || host.contains('@')
            {
                return Err(ConfigError(
                    "private-web requires APP_ORIGIN=https://your-domain with no trailing slash, path, query or credentials.".into(),
                ));
            }
        }
        let data_dir = get("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data"));
        let host: IpAddr = get("HOST")
            .unwrap_or_else(|| "127.0.0.1".into())
            .parse()
            .map_err(|_| ConfigError("HOST must be an IP address".into()))?;
        let port: u16 = get("PORT")
            .unwrap_or_else(|| "3000".into())
            .parse()
            .map_err(|_| ConfigError("PORT must be a number".into()))?;
        let admin_password = get("ADMIN_PASSWORD").unwrap_or_else(|| {
            if mode == Mode::Local {
                "fashion".into()
            } else {
                String::new()
            }
        });
        let trusted_proxies = get("TRUSTED_PROXIES")
            .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
            .unwrap_or_default();
        let mb = |name: &str, default: u64| -> Result<u64, ConfigError> {
            get(name)
                .map(|v| {
                    v.parse::<u64>()
                        .map_err(|_| ConfigError(format!("{name} must be a number")))
                })
                .transpose()
                .map(|v| v.unwrap_or(default))
        };
        Ok(Config {
            data_dir,
            host,
            port,
            mode,
            origin,
            admin_username: get("ADMIN_USERNAME")
                .unwrap_or_else(|| "admin".into())
                .to_lowercase(),
            admin_password,
            web_dir: get("WEB_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("dist")),
            metrics: matches!(get("METRICS").as_deref(), Some("on" | "true" | "1")),
            trusted_proxies,
            default_quota: mb("DEFAULT_QUOTA_MB", 2048)? * 1024 * 1024,
            max_upload: (mb("MAX_UPLOAD_MB", 32)? * 1024 * 1024) as usize,
            push: !matches!(get("PUSH").as_deref(), Some("off" | "false" | "0")),
            push_hosts: get("PUSH_HOSTS")
                .map(|v| {
                    v.split(',')
                        .map(|h| h.trim().to_ascii_lowercase())
                        .filter(|h| !h.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            push_allow_http: false,
            self_update: matches!(get("SELF_UPDATE").as_deref(), Some("on" | "true" | "1")),
            docker_socket: get("DOCKER_SOCKET")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/var/run/docker.sock")),
        })
    }

    /// Who push services can contact about this server's pushes (the VAPID `sub`).
    pub fn push_subject(&self) -> String {
        self.origin
            .clone()
            .unwrap_or_else(|| "https://github.com/lin8x/fashionablyquick".into())
    }

    /// Cookies need `Secure` behind HTTPS.
    pub fn secure_cookies(&self) -> bool {
        self.mode == Mode::PrivateWeb
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn cfg(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let m: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_vars(|k| m.get(k).cloned())
    }

    #[test]
    fn defaults_match_0_1_0() {
        let c = cfg(&[]).unwrap();
        assert_eq!(c.mode, Mode::Local);
        assert_eq!(c.port, 3000);
        assert_eq!(c.host.to_string(), "127.0.0.1");
        assert_eq!(
            (c.admin_username.as_str(), c.admin_password.as_str()),
            ("admin", "fashion")
        );
    }

    #[test]
    fn private_web_needs_an_exact_https_origin() {
        assert!(cfg(&[("DEPLOYMENT_MODE", "private-web")]).is_err());
        for bad in [
            "http://closet.example.com",
            "https://closet.example.com/",
            "https://a.example/path",
            "https://u:p@a.example",
        ] {
            assert!(
                cfg(&[("DEPLOYMENT_MODE", "private-web"), ("APP_ORIGIN", bad)]).is_err(),
                "{bad}"
            );
        }
        let c = cfg(&[
            ("DEPLOYMENT_MODE", "private-web"),
            ("APP_ORIGIN", "https://closet.example.com"),
        ])
        .unwrap();
        assert!(c.secure_cookies());
        assert!(
            c.admin_password.is_empty(),
            "no default password on the web"
        );
        assert!(cfg(&[("DEPLOYMENT_MODE", "public")]).is_err());
    }
}
