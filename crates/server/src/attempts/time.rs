//! The time of an attempt, read from its ledger: one pure function, so the
//! rules of `docs/DECISIONS.md` ("Exam runner") are tested without a
//! database (`time_tests.rs`). Times are milliseconds since the Unix epoch
//! at the database's clock.

use serde::Serialize;
use utoipa::ToSchema;

/// A minute in milliseconds.
const MINUTE_MS: i64 = 60_000;

/// How long after the time ran out a save is still taken: requests on the
/// way when it ran out.
pub const SAVE_GRACE_MS: i64 = 10_000;

/// What the attempt got at its start.
#[derive(Debug, Clone, Copy)]
pub struct Plan {
    /// When the student started.
    pub started_ms: i64,
    /// The test's minutes then.
    pub test_minutes: u16,
    /// The student's extra minutes.
    pub extra_minutes: u16,
    /// The test's close time: it cuts the test's minutes only. An on-site
    /// test has none: `i64::MAX`.
    pub closes_ms: i64,
}

/// A change of the attempt's time after its start, in the order it
/// happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The teacher gave minutes.
    Grant {
        /// When.
        at_ms: i64,
        /// How many.
        minutes: u16,
    },
    /// The student pressed "Start" after the time stopped.
    Resume {
        /// When.
        at_ms: i64,
    },
    /// The student submitted.
    Submit {
        /// When.
        at_ms: i64,
    },
}

impl Event {
    /// When it happened.
    const fn at_ms(self) -> i64 {
        match self {
            Self::Grant { at_ms, .. } | Self::Resume { at_ms } | Self::Submit { at_ms } => at_ms,
        }
    }
}

/// Why the time stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// The student submitted.
    Submitted,
    /// The time ran out.
    TimeUp,
}

/// Where the attempt's time stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// The student is answering until `deadline_ms`.
    Running {
        /// When the time runs out.
        deadline_ms: i64,
    },
    /// The time stopped; minutes given since then wait for "Start".
    Stopped {
        /// When it stopped.
        at_ms: i64,
        /// Why.
        ending: Ending,
        /// Minutes given after it stopped, not run yet.
        waiting_minutes: u32,
    },
}

/// `minutes` in milliseconds.
fn minutes_ms(minutes: impl Into<i64>) -> i64 {
    minutes.into().saturating_mul(MINUTE_MS)
}

/// The time of an attempt that started as `plan` says and then had
/// `events`, at `now_ms`.
///
/// The first run ends at the earlier of the start plus the test's minutes
/// and the close time, plus the extra minutes. A grant during a run moves
/// its end; a grant after a stop waits until a resume, which runs the
/// waiting minutes from then. Minutes left at a submit are not given back.
/// A resume with nothing waiting and a submit after a stop change nothing.
#[must_use]
pub fn time_at(plan: &Plan, events: &[Event], now_ms: i64) -> Time {
    let first_end = plan
        .started_ms
        .saturating_add(minutes_ms(plan.test_minutes))
        .min(plan.closes_ms.max(plan.started_ms));
    let mut time = Time::Running {
        deadline_ms: first_end.saturating_add(minutes_ms(plan.extra_minutes)),
    };
    for event in events {
        time = apply(run_out(time, event.at_ms()), *event);
    }
    run_out(time, now_ms)
}

/// `time` at `at_ms`: stopped if its run ended by then.
const fn run_out(time: Time, at_ms: i64) -> Time {
    match time {
        Time::Running { deadline_ms } if at_ms >= deadline_ms => Time::Stopped {
            at_ms: deadline_ms,
            ending: Ending::TimeUp,
            waiting_minutes: 0,
        },
        other => other,
    }
}

/// `time` after `event`.
fn apply(time: Time, event: Event) -> Time {
    match (time, event) {
        (Time::Running { deadline_ms }, Event::Grant { minutes, .. }) => Time::Running {
            deadline_ms: deadline_ms.saturating_add(minutes_ms(minutes)),
        },
        (Time::Running { .. }, Event::Submit { at_ms }) => Time::Stopped {
            at_ms,
            ending: Ending::Submitted,
            waiting_minutes: 0,
        },
        (
            Time::Stopped {
                at_ms,
                ending,
                waiting_minutes,
            },
            Event::Grant { minutes, .. },
        ) => Time::Stopped {
            at_ms,
            ending,
            waiting_minutes: waiting_minutes.saturating_add(u32::from(minutes)),
        },
        (
            Time::Stopped {
                waiting_minutes, ..
            },
            Event::Resume { at_ms },
        ) if waiting_minutes > 0 => Time::Running {
            deadline_ms: at_ms.saturating_add(minutes_ms(waiting_minutes)),
        },
        (unchanged, _) => unchanged,
    }
}

impl Time {
    /// Whether an answer saved at `now_ms` is taken: while the attempt
    /// runs, and up to `SAVE_GRACE_MS` after its time ran out; never after
    /// a submit.
    #[must_use]
    pub const fn takes_answers(self, now_ms: i64) -> bool {
        match self {
            Self::Running { .. } => true,
            Self::Stopped {
                at_ms,
                ending: Ending::TimeUp,
                ..
            } => now_ms.saturating_sub(at_ms) <= SAVE_GRACE_MS,
            Self::Stopped { .. } => false,
        }
    }

    /// Whether the student may press "Start" again: the time stopped and
    /// minutes wait.
    #[must_use]
    pub const fn may_resume(self) -> bool {
        matches!(self, Self::Stopped { waiting_minutes, .. } if waiting_minutes > 0)
    }
}

/// An attempt's time as the API gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AttemptTime {
    /// The student is answering.
    Running {
        /// When the time runs out, RFC 3339 in UTC.
        #[schema(format = DateTime)]
        deadline: String,
        /// Milliseconds left when the server answered: a client counts
        /// from this, not from its own clock.
        remaining_ms: i64,
    },
    /// The time stopped and the teacher gave minutes: they run once the
    /// student presses "Start".
    Waiting {
        /// The minutes given.
        minutes: u32,
    },
    /// The time stopped and nothing waits.
    Finished {
        /// Why it stopped.
        ending: Ending,
    },
}

impl AttemptTime {
    /// `time` at `now_ms`, for the API.
    #[must_use]
    pub fn new(time: Time, now_ms: i64) -> Self {
        match time {
            Time::Running { deadline_ms } => Self::Running {
                deadline: rfc3339(deadline_ms),
                remaining_ms: deadline_ms.saturating_sub(now_ms).max(0),
            },
            Time::Stopped {
                waiting_minutes, ..
            } if waiting_minutes > 0 => Self::Waiting {
                minutes: waiting_minutes,
            },
            Time::Stopped { ending, .. } => Self::Finished { ending },
        }
    }
}

/// `ms` since the Unix epoch as RFC 3339 in UTC to the second, such as
/// `2026-12-21T09:05:00Z` (Howard Hinnant's `civil_from_days`).
#[must_use]
pub fn rfc3339(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )
}
