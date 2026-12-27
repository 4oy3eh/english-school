//! A light limit on guessing passwords: after [`FREE_FAILURES`] failed
//! logins in a row, a username may try again only [`WAIT`] after its last
//! failure. A teacher lifts the wait at once.
//!
//! The count is kept per username, never per address: a class behind one
//! school address must not shut itself out. It lives in memory, so a restart
//! forgets it, and it counts unknown usernames too, so a refusal does not
//! tell which accounts exist. A classmate who types wrong passwords on
//! purpose delays a login by a minute at most.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Failed logins in a row that cost nothing.
pub const FREE_FAILURES: u32 = 10;

/// How long after its last failure a username that used its free failures
/// may try again.
pub const WAIT: Duration = Duration::from_mins(1);

/// A failure older than this is forgotten: the count starts again.
const FORGET_AFTER: Duration = Duration::from_mins(15);

/// Failed logins of one username.
#[derive(Clone, Copy)]
struct Failures {
    /// Failures in a row.
    count: u32,
    /// When the last one happened.
    last: Instant,
}

/// Failed logins per username (lower case), shared by every request.
#[derive(Default)]
pub struct LoginThrottle {
    failures: Mutex<HashMap<String, Failures>>,
}

/// Without the usernames: a debug print never lists who failed to log in.
impl std::fmt::Debug for LoginThrottle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LoginThrottle")
            .finish_non_exhaustive()
    }
}

impl LoginThrottle {
    /// How long `username` must still wait before a login is checked, or
    /// `None` when it may try now.
    #[must_use]
    pub fn wait_left(&self, username: &str, now: Instant) -> Option<Duration> {
        let failures = *self.lock().get(&key(username))?;
        if failures.count < FREE_FAILURES {
            return None;
        }
        WAIT.checked_sub(now.saturating_duration_since(failures.last))
            .filter(|left| !left.is_zero())
    }

    /// Counts a failed login of `username` at `now`.
    pub fn failed(&self, username: &str, now: Instant) {
        let mut all = self.lock();
        // Forget old failures so that a stream of unknown usernames cannot
        // grow the map without end.
        all.retain(|_, failures| now.saturating_duration_since(failures.last) < FORGET_AFTER);
        let failures = all.entry(key(username)).or_insert(Failures {
            count: 0,
            last: now,
        });
        failures.count = failures.count.saturating_add(1);
        failures.last = now;
        if failures.count == FREE_FAILURES {
            tracing::warn!(
                username = %key(username),
                "login: {FREE_FAILURES} failed logins in a row; the next waits {} s",
                WAIT.as_secs()
            );
        }
    }

    /// Forgets the failures of `username`: after a login, or when a teacher
    /// lifts the wait or sets a new password.
    pub fn clear(&self, username: &str) {
        self.lock().remove(&key(username));
    }

    /// The map, also after a thread panicked while holding it: a count is
    /// never left half written, so it stays usable.
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Failures>> {
        self.failures.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Usernames are compared without regard to case, as at login.
fn key(username: &str) -> String {
    username.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{FORGET_AFTER, FREE_FAILURES, LoginThrottle, WAIT};

    /// `count` failures of `username`, one second apart from `start`; the
    /// time of the last.
    fn fail(throttle: &LoginThrottle, username: &str, start: Instant, count: u32) -> Instant {
        let mut now = start;
        for _ in 0..count {
            now += Duration::from_secs(1);
            throttle.failed(username, now);
        }
        now
    }

    #[test]
    fn the_free_failures_cost_nothing() {
        let throttle = LoginThrottle::default();
        let last = fail(&throttle, "anna", Instant::now(), FREE_FAILURES - 1);
        assert_eq!(throttle.wait_left("anna", last), None);
    }

    #[test]
    fn after_the_free_failures_a_username_waits_from_its_last_failure() {
        let throttle = LoginThrottle::default();
        let last = fail(&throttle, "anna", Instant::now(), FREE_FAILURES);
        assert_eq!(throttle.wait_left("Anna ", last), Some(WAIT));
        let later = last + Duration::from_secs(20);
        assert_eq!(
            throttle.wait_left("anna", later),
            WAIT.checked_sub(Duration::from_secs(20))
        );
        assert_eq!(throttle.wait_left("anna", last + WAIT), None);
        assert_eq!(
            throttle.wait_left("boris", last),
            None,
            "other usernames may log in"
        );
    }

    #[test]
    fn clearing_lifts_the_wait() {
        let throttle = LoginThrottle::default();
        let last = fail(&throttle, "anna", Instant::now(), FREE_FAILURES);
        throttle.clear("ANNA");
        assert_eq!(throttle.wait_left("anna", last), None);
    }

    #[test]
    fn old_failures_are_forgotten() {
        let throttle = LoginThrottle::default();
        let last = fail(&throttle, "anna", Instant::now(), FREE_FAILURES - 1);
        let much_later = last + FORGET_AFTER;
        throttle.failed("anna", much_later);
        assert_eq!(throttle.wait_left("anna", much_later), None);
    }
}
