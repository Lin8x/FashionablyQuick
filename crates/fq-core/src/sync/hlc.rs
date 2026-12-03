//! Hybrid logical clocks.
//!
//! A timestamp is (wall-clock milliseconds, counter, device ID). It sorts like a wall clock but
//! never goes backwards on a device, and every op it stamps sorts after everything that device
//! had seen when it made the op. The string form sorts the same way as the value, so SQLite can
//! compare timestamps as text.

use serde::{Deserialize, Serialize};
use std::fmt;

/// How far ahead of this device's clock a remote timestamp may be before its ops are held back.
pub const MAX_SKEW_MS: u64 = 10 * 60 * 1000;

/// A hybrid logical clock timestamp.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hlc {
    /// Milliseconds since the Unix epoch, as the device saw it (never decreasing).
    pub wall_ms: u64,
    /// Orders events within the same millisecond.
    pub counter: u32,
    /// The device that made it (16 lowercase hex digits).
    pub node: String,
}

impl Hlc {
    /// The smallest timestamp, before anything.
    pub fn zero() -> Self {
        Hlc {
            wall_ms: 0,
            counter: 0,
            node: String::new(),
        }
    }
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:015}-{:010}-{}", self.wall_ms, self.counter, self.node)
    }
}

impl std::str::FromStr for Hlc {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut parts = s.splitn(3, '-');
        let wall = parts.next().ok_or("timestamp")?;
        let counter = parts.next().ok_or("timestamp")?;
        let node = parts.next().unwrap_or("");
        if wall.len() != 15
            || counter.len() != 10
            || !node.bytes().all(|b| b.is_ascii_hexdigit())
            || node.len() > 32
        {
            return Err("timestamp");
        }
        Ok(Hlc {
            wall_ms: wall.parse().map_err(|_| "timestamp")?,
            counter: counter.parse().map_err(|_| "timestamp")?,
            node: node.to_owned(),
        })
    }
}

impl Serialize for Hlc {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hlc {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// A remote timestamp too far ahead of this device's clock.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a device's clock is {ahead_ms} ms ahead of this one")]
pub struct ClockSkew {
    /// How far ahead.
    pub ahead_ms: u64,
}

/// One device's clock.
#[derive(Debug, Clone)]
pub struct Clock {
    last: Hlc,
}

impl Clock {
    /// A clock for `node`, continuing after `last` (from storage) if given.
    pub fn new(node: &str, last: Option<Hlc>) -> Self {
        let mut last = last.unwrap_or_else(Hlc::zero);
        last.node = node.to_owned();
        Clock { last }
    }

    /// The last timestamp issued or observed.
    pub fn last(&self) -> &Hlc {
        &self.last
    }

    /// A new timestamp for a local event, given the physical time.
    pub fn tick(&mut self, physical_ms: u64) -> Hlc {
        if physical_ms > self.last.wall_ms {
            self.last.wall_ms = physical_ms;
            self.last.counter = 0;
        } else {
            self.last.counter = self.last.counter.checked_add(1).unwrap_or_else(|| {
                // Counter exhausted within one millisecond: borrow the next millisecond.
                self.last.wall_ms += 1;
                0
            });
        }
        self.last.clone()
    }

    /// Takes a remote timestamp into account, so later local events sort after it. Refuses
    /// timestamps more than [`MAX_SKEW_MS`] ahead of the physical time.
    pub fn observe(&mut self, remote: &Hlc, physical_ms: u64) -> Result<(), ClockSkew> {
        if remote.wall_ms > physical_ms.saturating_add(MAX_SKEW_MS) {
            return Err(ClockSkew {
                ahead_ms: remote.wall_ms - physical_ms,
            });
        }
        let wall = self.last.wall_ms.max(remote.wall_ms).max(physical_ms);
        let counter = if wall == self.last.wall_ms && wall == remote.wall_ms {
            self.last.counter.max(remote.counter).saturating_add(1)
        } else if wall == self.last.wall_ms {
            self.last.counter.saturating_add(1)
        } else if wall == remote.wall_ms {
            remote.counter.saturating_add(1)
        } else {
            0
        };
        self.last.wall_ms = wall;
        self.last.counter = counter;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_never_go_backwards() {
        let mut c = Clock::new("aa", None);
        let a = c.tick(1000);
        let b = c.tick(1000);
        let back = c.tick(500); // the physical clock jumped back
        assert!(a < b && b < back);
        assert_eq!(back.wall_ms, 1000);
    }

    #[test]
    fn observing_orders_later_events_after_remote_ones() {
        let mut fast = Clock::new("01", None);
        let mut slow = Clock::new("02", None);
        let remote = fast.tick(5_000);
        slow.observe(&remote, 1_000).unwrap();
        let local = slow.tick(1_001);
        assert!(local > remote, "{local} > {remote}");
    }

    #[test]
    fn far_future_timestamps_are_refused() {
        let mut c = Clock::new("01", None);
        let future = Hlc {
            wall_ms: 10_000 + MAX_SKEW_MS + 1,
            counter: 0,
            node: "02".into(),
        };
        assert!(c.observe(&future, 10_000).is_err());
        let near = Hlc {
            wall_ms: 10_000 + MAX_SKEW_MS,
            counter: 0,
            node: "02".into(),
        };
        assert!(c.observe(&near, 10_000).is_ok());
    }

    #[test]
    fn string_form_sorts_like_the_value() {
        let mut ts = vec![
            Hlc {
                wall_ms: 2,
                counter: 0,
                node: "aa".into(),
            },
            Hlc {
                wall_ms: 1,
                counter: 99,
                node: "bb".into(),
            },
            Hlc {
                wall_ms: 1,
                counter: 100,
                node: "aa".into(),
            },
            Hlc {
                wall_ms: 1,
                counter: 100,
                node: "ab".into(),
            },
            Hlc {
                wall_ms: 1_700_000_000_000,
                counter: 0,
                node: "00".into(),
            },
        ];
        let mut strs: Vec<String> = ts.iter().map(|t| t.to_string()).collect();
        ts.sort();
        strs.sort();
        assert_eq!(strs, ts.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        for t in &ts {
            assert_eq!(&t.to_string().parse::<Hlc>().unwrap(), t);
        }
        assert!("nonsense".parse::<Hlc>().is_err());
    }
}
