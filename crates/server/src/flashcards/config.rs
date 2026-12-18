//! Factors of the flashcard grades and the FSRS target, with defaults from
//! `docs/DECISIONS.md` and overrides from environment variables.

use std::str::FromStr;

use crate::db;

/// Tunable factors of [`super::grade`] and of the scheduler.
///
/// They are a hypothesis (no study tested this mapping), so they are
/// configuration, not constants: each one can be changed without a build.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// A correct answer slower than this many medians is Hard
    /// (`FLASHCARDS_HARD_FACTOR`, default 2).
    pub hard_factor: f64,
    /// A correct answer faster than this many medians can be Easy
    /// (`FLASHCARDS_EASY_FACTOR`, default 0.7).
    pub easy_factor: f64,
    /// Answers with a usable time a student needs before time counts at all
    /// (`FLASHCARDS_MIN_TIMED_ANSWERS`, default 20).
    pub min_timed_answers: i64,
    /// Answers slower than this many milliseconds are distraction, not a
    /// speed signal (`FLASHCARDS_DISTRACTION_MS`, default 60 000).
    pub distraction_ms: i32,
    /// A review this many hours after the previous one of the same card
    /// counts as another day (`FLASHCARDS_NEW_DAY_HOURS`, default 12).
    /// Hours, not calendar days, so the server's time zone does not matter.
    pub new_day_hours: f64,
    /// Probability of recall FSRS schedules for
    /// (`FLASHCARDS_DESIRED_RETENTION`, default 0.9).
    pub desired_retention: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hard_factor: 2.0,
            easy_factor: 0.7,
            min_timed_answers: 20,
            distraction_ms: 60_000,
            new_day_hours: 12.0,
            desired_retention: 0.9,
        }
    }
}

impl Config {
    /// The defaults, each replaced by its environment variable when set.
    ///
    /// # Errors
    ///
    /// Fails when a set variable does not parse or the desired retention is
    /// not between 0 and 1.
    pub fn from_env() -> Result<Self, db::Error> {
        let defaults = Self::default();
        let config = Self {
            hard_factor: env_or("FLASHCARDS_HARD_FACTOR", defaults.hard_factor)?,
            easy_factor: env_or("FLASHCARDS_EASY_FACTOR", defaults.easy_factor)?,
            min_timed_answers: env_or("FLASHCARDS_MIN_TIMED_ANSWERS", defaults.min_timed_answers)?,
            distraction_ms: env_or("FLASHCARDS_DISTRACTION_MS", defaults.distraction_ms)?,
            new_day_hours: env_or("FLASHCARDS_NEW_DAY_HOURS", defaults.new_day_hours)?,
            desired_retention: env_or("FLASHCARDS_DESIRED_RETENTION", defaults.desired_retention)?,
        };
        if !(config.desired_retention > 0.0 && config.desired_retention < 1.0) {
            return Err("FLASHCARDS_DESIRED_RETENTION must be between 0 and 1".into());
        }
        Ok(config)
    }
}

/// The parsed value of the environment variable `name`, or `default` when
/// it is not set.
fn env_or<T: FromStr>(name: &str, default: T) -> Result<T, db::Error> {
    match std::env::var(name) {
        Ok(value) => value
            .trim()
            .parse()
            .map_err(|_| format!("{name}: cannot parse {value:?}").into()),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(format!("{name}: {error}").into()),
    }
}
