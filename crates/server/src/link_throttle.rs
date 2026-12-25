//! A limit on guessing test links (owner, 2026-12-25): after
//! [`FREE_MISSES`] lookups of links that do not exist within [`WINDOW`],
//! a client address gets `429` on every link, also on one that exists,
//! until the oldest of those misses is [`WINDOW`] old. Valid links are
//! refused too: otherwise a guesser past the limit would still learn which
//! of their guesses hit.
//!
//! The count is per address ([`crate::client`]), in memory: a restart
//! forgets it. A refusal is not a miss, so waiting ends on time. Only an
//! unknown link counts: a student who reloads a link that is not open yet
//! is never shut out.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use crate::client::ClientAddr;

/// Misses an address may make within [`WINDOW`] before it waits.
pub const FREE_MISSES: usize = 20;

/// The sliding window the misses are counted in.
pub const WINDOW: Duration = Duration::from_hours(1);

/// The recent misses per client address, shared by every request.
#[derive(Default)]
pub struct LinkThrottle {
    misses: Mutex<HashMap<ClientAddr, VecDeque<Instant>>>,
}

impl LinkThrottle {
    /// How long `client` must still wait before a link is looked up, or
    /// `None` when it may look now.
    #[must_use]
    pub fn wait_left(&self, client: ClientAddr, now: Instant) -> Option<Duration> {
        let all = self.lock();
        let misses = all.get(&client)?;
        let recent = misses
            .iter()
            .filter(|&&at| now.saturating_duration_since(at) < WINDOW);
        if recent.clone().count() < FREE_MISSES {
            return None;
        }
        let oldest = recent.min()?;
        WINDOW
            .checked_sub(now.saturating_duration_since(*oldest))
            .filter(|left| !left.is_zero())
    }

    /// Counts a lookup of a link that does not exist by `client` at `now`.
    pub fn missed(&self, client: ClientAddr, now: Instant) {
        let mut all = self.lock();
        // Forget old misses so that many addresses cannot grow the map
        // without end.
        all.retain(|_, misses| {
            misses.retain(|&at| now.saturating_duration_since(at) < WINDOW);
            !misses.is_empty()
        });
        let misses = all.entry(client).or_default();
        misses.push_back(now);
        // Only the last few decide when the wait ends.
        while misses.len() > FREE_MISSES {
            misses.pop_front();
        }
    }

    /// The map, also after a thread panicked while holding it: a count is
    /// never left half written, so it stays usable.
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ClientAddr, VecDeque<Instant>>> {
        self.misses.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        net::IpAddr,
        time::{Duration, Instant},
    };

    use super::{FREE_MISSES, LinkThrottle, WINDOW};
    use crate::client::ClientAddr;

    /// A client at `text`.
    fn client(text: &str) -> ClientAddr {
        ClientAddr(text.parse::<IpAddr>().ok())
    }

    /// `count` misses of `who`, one minute apart from `start`; the time of
    /// the last.
    fn miss(throttle: &LinkThrottle, who: ClientAddr, start: Instant, count: usize) -> Instant {
        let mut now = start;
        for _ in 0..count {
            now += Duration::from_mins(1);
            throttle.missed(who, now);
        }
        now
    }

    #[test]
    fn the_free_misses_cost_nothing() {
        let throttle = LinkThrottle::default();
        let anna = client("192.168.1.20");
        let last = miss(&throttle, anna, Instant::now(), FREE_MISSES - 1);
        assert_eq!(throttle.wait_left(anna, last), None);
    }

    #[test]
    fn after_the_free_misses_an_address_waits_until_the_oldest_is_an_hour_old() {
        let throttle = LinkThrottle::default();
        let anna = client("192.168.1.20");
        let start = Instant::now();
        let last = miss(&throttle, anna, start, FREE_MISSES);
        let oldest = start + Duration::from_mins(1);
        let full = WINDOW.checked_sub(last - oldest);
        assert_eq!(throttle.wait_left(anna, last), full);
        assert_eq!(throttle.wait_left(anna, oldest + WINDOW), None);
        assert_eq!(
            throttle.wait_left(client("192.168.1.21"), last),
            None,
            "other addresses may look"
        );
    }

    #[test]
    fn misses_older_than_the_window_are_forgotten() {
        let throttle = LinkThrottle::default();
        let anna = client("192.168.1.20");
        let last = miss(&throttle, anna, Instant::now(), FREE_MISSES - 1);
        let much_later = miss(&throttle, anna, last + WINDOW, 1);
        assert_eq!(throttle.wait_left(anna, much_later), None);
    }
}
