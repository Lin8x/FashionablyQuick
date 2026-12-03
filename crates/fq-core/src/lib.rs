//! Shared core of FashionablyQuick.
//!
//! Every app (desktop, Android, iOS, web) and the sync server use this crate for the data model,
//! encrypted storage, outfit generation, sync and crypto, so the rules exist in one place.
//!
//! This is the phase 1 skeleton: it only carries the app's identity. The product rules are ported
//! from the 0.1.0 app (the `legacy` branch) in phase 2.

/// Reverse-DNS application ID used by every platform build.
pub const APP_ID: &str = "io.github.lin8x.fashionablyquick";

/// Display name of the app.
pub const APP_NAME: &str = "FashionablyQuick";

/// Version of this build, from the workspace `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_is_reverse_dns_and_lowercase() {
        assert_eq!(APP_ID, APP_ID.to_ascii_lowercase());
        assert_eq!(APP_ID.split('.').count(), 4);
        assert!(APP_ID.ends_with(".fashionablyquick"));
    }

    #[test]
    fn version_is_semver() {
        let core = VERSION.split(['-', '+']).next().unwrap();
        let parts: Vec<_> = core.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION} is not x.y.z");
        assert!(
            parts.iter().all(|p| p.parse::<u64>().is_ok()),
            "{VERSION} is not numeric"
        );
    }
}
