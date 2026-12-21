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

/// Punctuation around a one-word or open answer: "The absence or misuse
/// of punctuation is ignored" (Cambridge).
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
    /// An answer not in the key goes to the teacher.
    pub review_unmatched: bool,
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
            review_unmatched,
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
            review_unmatched: *review_unmatched,
            points: *points,
        })
    }
}

/// The texts of a key as compared: normalized, blanks dropped, and the
/// punctuation around them gone when `trim` is set.
fn forms(texts: &[String], trim: bool) -> Vec<String> {
    texts
        .iter()
        .map(|text| prepared(text, trim))
        .filter(|text| !text.is_empty())
        .collect()
}

/// `text` normalized, the punctuation around it gone when `trim` is set.
fn prepared(text: &str, trim: bool) -> String {
    let text = normalize(text);
    if trim {
        text.trim_matches(EDGE_PUNCTUATION).to_owned()
    } else {
        text
    }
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
/// then the key, then the partial answers; an answer in neither scores 0,
/// and goes to the teacher when the item says so.
pub fn grade(key: &GapKey<'_>, answer: &str, level: Level) -> Mark {
    let points = f64::from(key.points);
    if answer.trim().is_empty() {
        return Mark::new(0.0, points, None);
    }
    let trim = key.max_words.is_some() || !key.partial.is_empty() || key.review_unmatched;
    let answer = prepared(answer, trim);
    let mut keys = forms(key.accepted, trim);
    keys.extend(forms(key.accepted_variants, trim));
    let rejected = forms(key.rejected, trim);
    let partial = forms(key.partial, trim);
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
        Verdict::NotInKey if key.review_unmatched => Mark {
            review: true,
            ..Mark::new(0.0, points, Some(Note::NotInKey))
        },
        Verdict::Rejected | Verdict::NotInKey => Mark::new(0.0, points, None),
    }
}

#[cfg(test)]
#[path = "gap_tests.rs"]
mod tests;
