//! The FSRS grade of an answer, derived from correctness and response time
//! (`docs/DECISIONS.md`, "Flashcard grades"): the student never picks it.

use serde::Serialize;
use utoipa::ToSchema;

use super::Config;

/// FSRS grade of one review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    /// The answer is wrong.
    Again,
    /// Correct, but much slower than usual for the student.
    Hard,
    /// Correct, at the usual speed.
    Good,
    /// Correct and fast, and the previous review on another day was too.
    Easy,
}

impl Grade {
    /// The value stored in `answer_events.grade`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Again => "again",
            Self::Hard => "hard",
            Self::Good => "good",
            Self::Easy => "easy",
        }
    }
}

/// What the grade of one answer depends on.
#[derive(Debug, Clone, Copy)]
pub struct Answer {
    /// Whether the typed answer matches the card.
    pub correct: bool,
    /// Milliseconds to the first correct letter, if there was one.
    pub response_ms: Option<i32>,
    /// The student's median response time, or `None` while they have fewer
    /// than [`Config::min_timed_answers`] answers with a usable time.
    pub median_ms: Option<f64>,
    /// The previous review of this card was on the same day (less than
    /// [`Config::new_day_hours`] ago).
    pub same_day: bool,
    /// Milliseconds to the first correct letter in the previous review of
    /// this card, if that review was correct.
    pub previous_correct_ms: Option<i32>,
}

/// The grade of `answer` under the factors in `config`.
#[must_use]
pub fn grade(answer: &Answer, config: &Config) -> Grade {
    if !answer.correct {
        return Grade::Again;
    }
    let (Some(response), Some(median)) = (usable_ms(answer.response_ms, config), answer.median_ms)
    else {
        // Too few answers yet, or no usable time: time is ignored.
        return Grade::Good;
    };
    if response > config.hard_factor * median {
        return Grade::Hard;
    }
    let fast = |ms: f64| ms < config.easy_factor * median;
    let previous_fast = usable_ms(answer.previous_correct_ms, config).is_some_and(fast);
    // Easy is earned only across days: a repeat on the same day is at most Good.
    if fast(response) && previous_fast && !answer.same_day {
        Grade::Easy
    } else {
        Grade::Good
    }
}

/// `ms` as a speed signal, or `None` when it is missing or so slow that the
/// student was distracted.
fn usable_ms(ms: Option<i32>, config: &Config) -> Option<f64> {
    ms.filter(|&ms| ms <= config.distraction_ms).map(f64::from)
}

/// Whether `typed` matches `expected`, ignoring case and extra whitespace.
#[must_use]
pub fn is_correct(typed: &str, expected: &str) -> bool {
    normalize(typed) == normalize(expected)
}

/// Lower case, words separated by single spaces.
fn normalize(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Answer, Config, Grade, grade, is_correct};

    /// A correct answer of a student whose median is 2 s, on a new day,
    /// after a slow previous review.
    fn answer(response_ms: i32) -> Answer {
        Answer {
            correct: true,
            response_ms: Some(response_ms),
            median_ms: Some(2_000.0),
            same_day: false,
            previous_correct_ms: Some(3_000),
        }
    }

    fn graded(answer: &Answer) -> Grade {
        grade(answer, &Config::default())
    }

    #[test]
    fn a_wrong_answer_is_again() {
        let wrong = Answer {
            correct: false,
            ..answer(500)
        };
        assert_eq!(graded(&wrong), Grade::Again);
    }

    #[test]
    fn slower_than_twice_the_median_is_hard() {
        assert_eq!(graded(&answer(4_001)), Grade::Hard);
        assert_eq!(graded(&answer(4_000)), Grade::Good);
    }

    #[test]
    fn a_normal_or_fast_answer_is_good() {
        assert_eq!(graded(&answer(2_000)), Grade::Good);
        // Fast, but the previous review was slow.
        assert_eq!(graded(&answer(1_000)), Grade::Good);
    }

    #[test]
    fn fast_twice_on_different_days_is_easy() {
        let fast = Answer {
            previous_correct_ms: Some(1_000),
            ..answer(1_000)
        };
        assert_eq!(graded(&fast), Grade::Easy);
        // 0.7 × 2 s = 1.4 s is not faster than the limit.
        let at_limit = Answer {
            previous_correct_ms: Some(1_000),
            ..answer(1_400)
        };
        assert_eq!(graded(&at_limit), Grade::Good);
    }

    #[test]
    fn a_repeat_on_the_same_day_is_at_most_good() {
        let repeat = Answer {
            same_day: true,
            previous_correct_ms: Some(1_000),
            ..answer(1_000)
        };
        assert_eq!(graded(&repeat), Grade::Good);
    }

    #[test]
    fn time_is_ignored_until_the_student_has_enough_answers() {
        let new_student = Answer {
            median_ms: None,
            ..answer(30_000)
        };
        assert_eq!(graded(&new_student), Grade::Good);
    }

    #[test]
    fn a_distracted_answer_is_no_speed_signal() {
        assert_eq!(graded(&answer(60_001)), Grade::Good);
        assert_eq!(graded(&answer(60_000)), Grade::Hard);
        let distracted_before = Answer {
            previous_correct_ms: Some(60_001),
            ..answer(1_000)
        };
        assert_eq!(graded(&distracted_before), Grade::Good);
    }

    #[test]
    fn a_correct_answer_without_a_time_is_good() {
        let pasted = Answer {
            response_ms: None,
            ..answer(0)
        };
        assert_eq!(graded(&pasted), Grade::Good);
    }

    #[test]
    fn answers_match_regardless_of_case_and_spaces() {
        assert!(is_correct("  Ice  Cream ", "ice cream"));
        assert!(is_correct("ÜBER", "über"));
        assert!(!is_correct("ice-cream", "ice cream"));
    }
}
