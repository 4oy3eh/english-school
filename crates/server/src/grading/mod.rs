//! Marking answers by the answer key, ported from the old version's
//! `grading/` and checked against the Cambridge handbooks. Pure functions:
//! no clock, no database, nothing from the integrity data. Spelling must
//! be right everywhere (owner, 2026-12-21); an answer not in the key is
//! wrong (owner, 2026-12-22): what else should count is added to the key
//! when the exam is made.

mod choose_one;
mod gap;
mod kwt;
mod normalize;
mod numbers;
mod words;
pub mod writing;
pub mod writing_scale;

pub use choose_one::{Role, Task, choose_one};
pub use normalize::normalize;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::exams::{content::Level, item::Item};

/// Why an item got its marks, for the teacher; the page words it. Stored
/// as JSON with its `code`, such as `{"code": "halves", "right": 1}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Note {
    /// No answer.
    Blank,
    /// Two answers offered (`in/on`).
    TwoAnswers,
    /// More words than the gap takes.
    TooManyWords {
        /// Words of the answer.
        count: usize,
        /// Most words allowed.
        most: u8,
    },
    /// A partial answer of the key.
    Partial,
    /// A key word transformation outside its word limits.
    WordCount {
        /// Words of the answer, key word included.
        count: usize,
        /// Fewest words allowed.
        fewest: u8,
        /// Most words allowed.
        most: u8,
    },
    /// The key word is missing or changed.
    KeyWordMissing,
    /// A key word transformation's right halves, 0 to 2.
    Halves {
        /// Right halves.
        right: u8,
    },
}

/// The marks of one answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// Marks given.
    pub awarded: f64,
    /// Marks of a fully right answer.
    pub max: f64,
    /// Why, when it is not plain right or wrong.
    pub note: Option<Note>,
}

impl Mark {
    /// `awarded` of `max`.
    const fn new(awarded: f64, max: f64, note: Option<Note>) -> Self {
        Self { awarded, max, note }
    }

    /// Whether every mark was given.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.awarded >= self.max
    }
}

/// Marks of `answer` to `item` in an exam of `level`; `None` for an item a
/// person marks (writing, colouring, drawing). A mark-the-row answer is
/// `1` for marked, right or wrong per row; the reasoning tests' per-section
/// marking (a wrong mark cancels a right one) comes with them.
#[must_use]
pub fn grade(item: &Item, answer: &str, level: Level) -> Option<Mark> {
    let all_or_nothing = |right: bool, points: u8| {
        let max = f64::from(points);
        Mark::new(if right { max } else { 0.0 }, max, None)
    };
    Some(match item {
        Item::SingleChoice {
            correct, points, ..
        }
        | Item::Matching {
            correct, points, ..
        } => all_or_nothing(answer == correct, *points),
        Item::MarkToggle { correct, .. } => all_or_nothing((answer == "1") == *correct, 1),
        Item::GapFill { .. } => gap::grade(&gap::GapKey::of(item)?, answer, level),
        Item::KeyWordTransformation { .. } => kwt::grade(&kwt::KwtKey::of(item)?, answer, level),
        Item::OpenWriting { .. } | Item::ColourTask { .. } | Item::Drawing { .. } => return None,
    })
}
