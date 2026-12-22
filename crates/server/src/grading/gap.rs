//! A typed gap. Spelling must be right (owner, 2026-12-21): an answer is
//! right when it is in the key, after [`normalize`] and with numbers
//! compared by value; the key's `accepted_variants` are the misspellings
//! Cambridge's own key accepts.

use super::{
    Mark, Note,
    normalize::normalize,
    numbers::canonical_numbers,
    words::{answer_words, has_two_answers},
};
use crate::exams::{content::Level, item::Item};

/// Punctuation around an answer: "The absence or misuse of punctuation is
/// ignored" (Cambridge).
const EDGE_PUNCTUATION: &[char] = &[
    ' ', '.', ',', ';', ':', '!', '?', '"', '(', ')', '[', ']', '{', '}',
];

/// The key of one gap.
pub struct GapKey<'a> {
    /// Right answers.
    pub accepted: &'a [String],
    /// Misspellings the Cambridge key accepts.
    pub accepted_variants: &'a [String],
    /// Answers that are wrong whatever else matches.
    pub rejected: &'a [String],
    /// Answers worth part of the marks.
    pub partial: &'a [String],
    /// Marks of a partial answer; none means half of `points`.
    pub partial_points: Option<f64>,
    /// Most words of the answer.
    pub max_words: Option<u8>,
    /// Marks of a right answer.
    pub points: u8,
}

impl<'a> GapKey<'a> {
    /// The key of `item`, if it is a gap.
    pub fn of(item: &'a Item) -> Option<Self> {
        let Item::GapFill {
            accepted,
            accepted_variants,
            rejected,
            partial,
            partial_points,
            max_words,
            points,
            ..
        } = item
        else {
            return None;
        };
        Some(Self {
            accepted,
            accepted_variants,
            rejected,
            partial,
            partial_points: *partial_points,
            max_words: *max_words,
            points: *points,
        })
    }
}

/// The texts of a key as compared: prepared, blanks dropped.
fn forms(texts: &[String]) -> Vec<String> {
    texts
        .iter()
        .map(|text| prepared(text))
        .filter(|text| !text.is_empty())
        .collect()
}

/// `text` normalized, without the punctuation around it.
fn prepared(text: &str) -> String {
    normalize(text).trim_matches(EDGE_PUNCTUATION).to_owned()
}

/// How an answer compares with one list of right answers.
#[derive(PartialEq, Eq)]
enum Verdict {
    /// It is one of them.
    Right,
    /// It is a rejected form, or has a rejected form's value.
    Rejected,
    /// Neither.
    NotInKey,
}

/// `answer` against `keys`: the same text, then a rejected form, then the
/// same value with numbers as digits. A rejected value wins over an
/// accepted spelling of it, except the literal key.
fn compare(answer: &str, keys: &[String], rejected: &[String]) -> Verdict {
    if keys.iter().any(|key| key == answer) {
        return Verdict::Right;
    }
    if rejected.iter().any(|form| form == answer) {
        return Verdict::Rejected;
    }
    let value = canonical_numbers(answer);
    if rejected.iter().any(|form| canonical_numbers(form) == value) {
        return Verdict::Rejected;
    }
    if keys.iter().any(|key| canonical_numbers(key) == value) {
        return Verdict::Right;
    }
    Verdict::NotInKey
}

/// Marks of `answer`. The word limit is checked first (two answers or more
/// words than allowed score 0, unless the answer is itself in the key);
/// then the key, then the partial answers; an answer in neither scores 0.
/// What else should count is added to the key when the exam is made.
pub fn grade(key: &GapKey<'_>, answer: &str, level: Level) -> Mark {
    let points = f64::from(key.points);
    if answer.trim().is_empty() {
        return Mark::new(0.0, points, None);
    }
    let answer = prepared(answer);
    let mut keys = forms(key.accepted);
    keys.extend(forms(key.accepted_variants));
    let rejected = forms(key.rejected);
    let partial = forms(key.partial);
    if let Some(most) = key.max_words
        && !keys.contains(&answer)
        && !partial.contains(&answer)
    {
        if has_two_answers(&answer) {
            return Mark::new(0.0, points, Some(Note::TwoAnswers));
        }
        let count = answer_words(&answer, level);
        if count > usize::from(most) {
            return Mark::new(0.0, points, Some(Note::TooManyWords { count, most }));
        }
    }
    match compare(&answer, &keys, &rejected) {
        Verdict::Right => Mark::new(points, points, None),
        Verdict::NotInKey if compare(&answer, &partial, &rejected) == Verdict::Right => {
            let part = key.partial_points.unwrap_or(points / 2.0);
            Mark::new(part, points, Some(Note::Partial))
        }
        Verdict::Rejected | Verdict::NotInKey => Mark::new(0.0, points, None),
    }
}

#[cfg(test)]
#[path = "gap_tests.rs"]
mod tests;
