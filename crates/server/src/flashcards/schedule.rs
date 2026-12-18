//! The next memory state and interval of a card after a review (FSRS-7 with
//! its default parameters, through the `fsrs` crate).

use fsrs::{FSRS, MemoryState};

use super::{Config, Grade};
use crate::db;

/// Longest interval the scheduler gives, in days (about 100 years): keeps a
/// due date that Postgres can store whatever FSRS returns.
pub const MAX_INTERVAL_DAYS: f32 = 36_500.0;

/// FSRS state of a card for one student, as `card_states` stores it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardMemory {
    /// Days until recall probability falls to 90 %.
    pub stability: f32,
    /// How hard the card is for the student, 1 to 10.
    pub difficulty: f32,
    /// The fast stability trace of FSRS-7.
    pub stability_fast: f32,
}

/// The state after a review and the days until the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Next {
    /// Memory state to store.
    pub memory: CardMemory,
    /// Days until the card is due again; can be a fraction (minutes after
    /// Again).
    pub interval_days: f32,
}

/// The FSRS model with the grading factors: shared by every request.
#[derive(Debug, Clone)]
pub struct Scheduler {
    model: FSRS,
    /// Factors of the grades and the desired retention.
    pub config: Config,
}

impl Scheduler {
    /// A scheduler with the default FSRS-7 parameters.
    ///
    /// # Errors
    ///
    /// Fails when the `fsrs` crate rejects its own default parameters.
    pub fn new(config: Config) -> Result<Self, db::Error> {
        Ok(Self {
            model: FSRS::new(&[])?,
            config,
        })
    }

    /// The state after a review with `grade`, given the state before it
    /// (`None` for a new card) and the days since the previous review.
    ///
    /// # Errors
    ///
    /// Fails when FSRS rejects the state or returns an interval that is not
    /// a number.
    pub fn next(
        &self,
        previous: Option<CardMemory>,
        elapsed_days: f32,
        grade: Grade,
    ) -> Result<Next, db::Error> {
        let previous = previous.map(|memory| MemoryState {
            stability: memory.stability,
            difficulty: memory.difficulty,
            stability_fast: memory.stability_fast,
        });
        let states = self.model.next_states_with_elapsed_days(
            previous,
            self.config.desired_retention,
            elapsed_days.max(0.0),
        )?;
        let state = match grade {
            Grade::Again => states.again,
            Grade::Hard => states.hard,
            Grade::Good => states.good,
            Grade::Easy => states.easy,
        };
        if state.interval.is_nan() {
            return Err("FSRS returned an interval that is not a number".into());
        }
        Ok(Next {
            memory: CardMemory {
                stability: state.memory.stability,
                difficulty: state.memory.difficulty,
                stability_fast: state.memory.stability_fast,
            },
            interval_days: state.interval.clamp(0.0, MAX_INTERVAL_DAYS),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Grade, Scheduler};

    #[test]
    fn a_better_grade_waits_longer() -> Result<(), crate::db::Error> {
        let scheduler = Scheduler::new(Config::default())?;
        let again = scheduler.next(None, 0.0, Grade::Again)?.interval_days;
        let hard = scheduler.next(None, 0.0, Grade::Hard)?.interval_days;
        let good = scheduler.next(None, 0.0, Grade::Good)?.interval_days;
        let easy = scheduler.next(None, 0.0, Grade::Easy)?.interval_days;
        assert!(
            again < hard && hard < good && good < easy,
            "{again} {hard} {good} {easy}"
        );
        // Again brings the card back within the same session.
        assert!(again < 1.0 / 24.0, "{again}");
        Ok(())
    }

    #[test]
    fn a_good_review_after_the_interval_grows_it() -> Result<(), crate::db::Error> {
        let scheduler = Scheduler::new(Config::default())?;
        let first = scheduler.next(None, 0.0, Grade::Good)?;
        let second = scheduler.next(Some(first.memory), first.interval_days, Grade::Good)?;
        assert!(
            second.interval_days > first.interval_days,
            "{first:?} {second:?}"
        );
        Ok(())
    }
}
