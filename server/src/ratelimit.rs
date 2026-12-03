//! A small per-client rate limiter (fixed one-minute windows, in memory).
//!
//! The client is the connecting address, or the first `X-Forwarded-For` address when the
//! connection comes from a proxy listed in `TRUSTED_PROXIES`.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Window start and count, per (client, bucket).
type Windows = HashMap<(IpAddr, &'static str), (Instant, u32)>;

/// Counts requests per client and bucket.
#[derive(Default)]
pub struct RateLimiter {
    windows: Mutex<Windows>,
}

impl RateLimiter {
    /// Records a request; `false` when the client is over `per_minute` for `bucket`.
    pub fn allow(&self, ip: IpAddr, bucket: &'static str, per_minute: u32) -> bool {
        let mut w = self.windows.lock().expect("rate limiter lock");
        let now = Instant::now();
        if w.len() > 50_000 {
            w.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(60));
        }
        let entry = w.entry((ip, bucket)).or_insert((now, 0));
        if now.duration_since(entry.0) >= Duration::from_secs(60) {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= per_minute
    }
}

/// The client address for rate limiting.
pub fn client_ip(peer: IpAddr, forwarded: Option<&str>, trusted: &[IpAddr]) -> IpAddr {
    if trusted.contains(&peer)
        && let Some(first) = forwarded
            .and_then(|f| f.split(',').next())
            .and_then(|s| s.trim().parse().ok())
    {
        return first;
    }
    peer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_per_client_and_bucket() {
        let r = RateLimiter::default();
        let a: IpAddr = "10.0.0.1".parse().unwrap();
        let b: IpAddr = "10.0.0.2".parse().unwrap();
        for _ in 0..5 {
            assert!(r.allow(a, "auth", 5));
        }
        assert!(!r.allow(a, "auth", 5));
        assert!(r.allow(a, "api", 5), "buckets are separate");
        assert!(r.allow(b, "auth", 5), "clients are separate");
    }

    #[test]
    fn forwarded_addresses_count_only_from_trusted_proxies() {
        let proxy: IpAddr = "172.18.0.2".parse().unwrap();
        let other: IpAddr = "203.0.113.9".parse().unwrap();
        assert_eq!(
            client_ip(proxy, Some("198.51.100.4, 172.18.0.2"), &[proxy]).to_string(),
            "198.51.100.4"
        );
        assert_eq!(client_ip(other, Some("198.51.100.4"), &[proxy]), other);
    }
}
