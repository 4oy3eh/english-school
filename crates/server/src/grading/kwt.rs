//! Key word transformation (B2–C2 Use of English Part 4), by the Cambridge
//! handbooks: the answer has `min_words` to `max_words` words, key word
//! included, contractions counted in full; the key word is used unchanged;
//! the answer is marked in two halves, a mark each; punctuation and case
//! are ignored, spelling is not, and two answers score 0.

use super::{
    Mark, Note,
    words::{comparable, has_two_answers, token_words, tokens},
};
use crate::exams::{
    content::Level,
    item::{Item, KwtAnswer},
};

/// The key of one key word transformation, as read for its exam's level.
pub struct KwtKey<'a> {
    /// The word the answer must use unchanged.
    pub key_word: &'a str,
    /// The accepted answers in halves.
    pub answers: &'a [KwtAnswer],
    /// Fewest words, key word included.
    pub min_words: u8,
    /// Most words, key word included.
    pub max_words: u8,
    /// Marks of both halves right.
    pub points: u8,
}

impl<'a> KwtKey<'a> {
    /// The key of `item`, if it is a key word transformation.
    pub fn of(item: &'a Item) -> Option<Self> {
        let Item::KeyWordTransformation {
            key_word,
            answers,
            min_words,
            max_words,
            points,
            ..
        } = item
        else {
            return None;
        };
        Some(Self {
            key_word,
            answers,
            min_words: *min_words,
            max_words: *max_words,
            points: *points,
        })
    }
}

/// Marks of `answer`: a share of the points per right half, 0 when a hard
/// rule is broken (blank, two answers, word count, key word).
pub fn grade(key: &KwtKey<'_>, answer: &str, level: Level) -> Mark {
    let points = f64::from(key.points);
    let zero = |note| Mark::new(0.0, points, Some(note));
    if answer.trim().is_empty() {
        return zero(Note::Blank);
    }
    if has_two_answers(answer) {
        return zero(Note::TwoAnswers);
    }
    let words = tokens(answer);
    let count: usize = words.iter().map(|word| token_words(word, level)).sum();
    if !(usize::from(key.min_words)..=usize::from(key.max_words)).contains(&count) {
        return zero(Note::WordCount {
            count,
            fewest: key.min_words,
            most: key.max_words,
        });
    }
    if !has_key_word(&words, key.key_word) {
        return zero(Note::KeyWordMissing);
    }
    let right = halves(&words, key.answers);
    let awarded = (points * f64::from(right) / 2.0 * 100.0).round() / 100.0;
    Mark::new(awarded, points, Some(Note::Halves { right }))
}

/// Whether the key word is in the answer unchanged: as its own word or
/// words, or inside an unambiguous contraction (`didn't` for NOT).
fn has_key_word(words: &[String], key_word: &str) -> bool {
    let key = tokens(key_word);
    if key.is_empty() {
        return false;
    }
    [words.to_vec(), comparable(words)]
        .iter()
        .any(|sequence| sequence.windows(key.len()).any(|window| window == key))
}

/// The most right halves (0 to 2) over every accepted answer and every
/// point the answer could be split at.
fn halves(words: &[String], answers: &[KwtAnswer]) -> u8 {
    let full = comparable(words);
    let forms = |texts: &[String]| -> Vec<Vec<String>> {
        texts
            .iter()
            .filter(|text| !text.trim().is_empty())
            .map(|text| comparable(&tokens(text)))
            .collect()
    };
    let mut best = 0;
    for answer in answers {
        let (first, second) = (forms(&answer.part_a), forms(&answer.part_b));
        for split in 0..=full.len() {
            let (before, after) = full.split_at(split);
            let right = u8::from(first.iter().any(|form| form == before))
                + u8::from(second.iter().any(|form| form == after));
            best = best.max(right);
        }
    }
    best
}

#[cfg(test)]
#[path = "kwt_tests.rs"]
mod tests;
