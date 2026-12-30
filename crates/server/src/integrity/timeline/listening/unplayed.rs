//! The answers under a recording whose start is unknown, mostly one the
//! student's player never started: they cannot be placed against clues,
//! so the `listening` report lists and counts them apart. That such
//! answers are there is the sign (`integrity_flags` flags `never_played`).

use std::fmt::Write as _;

use super::{Play, guess_chance, report::percent};
use crate::integrity::{events::Kind, timeline::Data};

/// A question answered under a recording with no start.
#[derive(Clone, Debug)]
pub struct Unplayed {
    /// The item.
    pub item: i64,
    /// Its part.
    pub section: i64,
    /// `L8` with clues, else its part and number.
    pub question: String,
    /// Options to choose from; 0 for a written answer or without clues.
    pub choices: i16,
    /// Whether the key accepts the final answer; none without marks.
    pub right: Option<bool>,
}

impl Unplayed {
    /// The question with its result: `L8 right`, `L9 wrong`, `L10`.
    #[must_use]
    pub fn line(&self) -> String {
        match self.right {
            Some(true) => format!("{} right", self.question),
            Some(false) => format!("{} wrong", self.question),
            None => self.question.clone(),
        }
    }
}

/// Every answered question of `plays` whose recording has no start.
#[must_use]
pub fn answered(data: &Data, plays: &[&Play]) -> Vec<Unplayed> {
    let events = data.events(data.attempt);
    let was_answered = |item: i64| {
        (events.iter()).any(|event| event.kind == Kind::Answer && event.item_id == Some(item))
    };
    let mut found = Vec::new();
    for play in plays.iter().filter(|play| play.start.is_none()) {
        for &item in play.items.iter().filter(|item| was_answered(**item)) {
            let heard = data.heard.get(&item);
            found.push(Unplayed {
                item,
                section: data.items.get(&item).map_or(0, |found| found.section_id),
                question: heard.map_or_else(
                    || data.question_name(item),
                    |heard| format!("L{}", heard.number),
                ),
                choices: heard.map_or(0, |heard| heard.choices),
                right: data.right_by_key(data.attempt, item),
            });
        }
    }
    found
}

/// `answers` counted: `no start N (right M; K of J choices right: P by
/// guessing)`; none when there are none.
#[must_use]
pub fn tally(answers: &[&Unplayed]) -> Option<String> {
    if answers.is_empty() {
        return None;
    }
    let right = answers.iter().filter(|one| one.right == Some(true)).count();
    let mut text = format!("no start {} (right {right}", answers.len());
    let choices: Vec<f64> = (answers.iter())
        .filter(|one| one.choices > 0)
        .map(|one| 1.0 / f64::from(one.choices))
        .collect();
    let hits = (answers.iter())
        .filter(|one| one.choices > 0 && one.right == Some(true))
        .count();
    if hits > 0 {
        let chance = percent(guess_chance(&choices, hits));
        let _ = write!(
            text,
            "; {hits} of {} choices right: {chance} by guessing",
            choices.len()
        );
    }
    text.push(')');
    Some(text)
}
