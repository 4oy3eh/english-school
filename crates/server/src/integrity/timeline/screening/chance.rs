//! What chance cannot explain: answers right though clicked too fast to
//! read (`beyond_chance`, with the probability of guessing as well), and
//! rare wrong answers identical with another attempt
//! (`shared_rare_wrong`).

use std::collections::HashMap;

use super::{
    super::{
        Data,
        returns::{CLICK_SECONDS, FAST_WPM},
        text::{item_words, read_item},
    },
    Extra, Flag, Tier, count, first_answers, present_s, section_of,
};
use crate::{grading::normalize, integrity::events::Kind};

/// Questions with options answered too fast to read, and of them right,
/// before a probability means much.
const CHANCE_MIN: usize = 4;

/// A probability of guessing so well under this is beyond any real
/// chance: one in a thousand.
const CHANCE_P: f64 = 0.001;

/// Fewest attempts answering a question before an answer can be rare.
const RARE_MIN_ANSWERED: usize = 4;

/// A wrong answer is rare when at most this share of the attempts
/// answering the question gave it (and never more than two attempts when
/// that share is smaller): a popular distractor is no evidence.
const RARE_SHARE: f64 = 0.2;

/// Rare wrong answers shared with one other attempt that annul.
const SHARED_MIN: usize = 3;

/// Both checks on the attempt `data.attempt`.
pub(super) fn check(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    beyond_chance(data, flags);
    shared_rare_wrong(data, extra, flags);
}

/// The options of a question one guesses among; none without options.
fn options(data: &Data, item: i64) -> Option<usize> {
    let found = data.items.get(&item)?;
    let options = found.content.get("options")?.as_array()?.len();
    (options >= 2).then_some(options)
}

/// The read questions with options answered too fast to read: each
/// answer comes sooner after its part was first seen than a fast reader
/// needs for it and every question answered before it in the part. Each
/// with whether it is right and its chance of a guess.
fn too_fast(data: &Data) -> Vec<(i64, bool, f64)> {
    let own = data.own();
    let mut needed: HashMap<i64, f64> = HashMap::new();
    let mut found = Vec::new();
    for (at, item) in first_answers(data, data.attempt) {
        let Some(question) = data.items.get(&item).filter(|found| read_item(found)) else {
            continue;
        };
        let Some(&seen) = own.seen.get(&question.section_id) else {
            continue;
        };
        let words = count(item_words(question));
        let sum = needed.entry(question.section_id).or_insert(0.0);
        *sum += words / FAST_WPM * 60.0 + CLICK_SECONDS;
        let in_time = present_s(data, data.attempt, seen, at) >= *sum;
        if let (false, Some(options)) = (in_time, options(data, item)) {
            let right = data.right_by_key(data.attempt, item) == Some(true);
            found.push((item, right, 1.0 / count(options)));
        }
    }
    found
}

/// The probability of `right` or more right of `of` guesses, each right
/// with `chance`.
fn at_least(right: usize, of: usize, chance: f64) -> f64 {
    let mut term = (1.0 - chance).powi(i32::try_from(of).unwrap_or(i32::MAX));
    let mut total = if right == 0 { term } else { 0.0 };
    for done in 1..=of {
        // C(n, k) p^k q^(n-k) from the term before.
        term *= count(of - done + 1) / count(done) * chance / (1.0 - chance).max(f64::EPSILON);
        if done >= right {
            total += term;
        }
    }
    total.min(1.0)
}

/// Questions clicked too fast to read and still right, beyond any real
/// chance of guessing: annul, with the probability.
fn beyond_chance(data: &Data, flags: &mut Vec<Flag>) {
    let fast = too_fast(data);
    let right = fast.iter().filter(|(_, right, _)| *right).count();
    if fast.len() < CHANCE_MIN || right < CHANCE_MIN {
        return;
    }
    let chance = fast.iter().map(|(_, _, chance)| chance).sum::<f64>() / count(fast.len());
    let probability = at_least(right, fast.len(), chance);
    if probability >= CHANCE_P {
        return;
    }
    let first = fast.first().map_or(0, |(item, _, _)| *item);
    let evidence = format!(
        "{right} of {} questions with options right though answered sooner than a fast reader \
         could read them (250 words a minute and 2 s a click, from the part's first view); \
         the chance of guessing so well is {probability:.1e}. From {}.",
        fast.len(),
        data.question_name(first)
    );
    let numbers = [
        ("too_fast", count(fast.len())),
        ("right", count(right)),
        ("guess_chance", chance),
        ("probability", probability),
    ];
    let mut flag = Flag::new(
        "beyond_chance",
        Tier::Annul,
        section_of(data, first),
        &numbers,
        evidence,
    );
    // Rounded to two decimals the probability would read 0.
    flag.numbers.insert("probability".to_owned(), probability);
    flags.push(flag);
}

/// An answer given to a question: the attempt, its item, the answer
/// normalized.
type Given = (i64, i64, String);

/// Every attempt's non-empty answers to questions marked by the key (not
/// Writing), by the question's content.
fn answers_by_question<'a>(data: &'a Data, extra: &Extra) -> HashMap<&'a str, Vec<Given>> {
    let mut by_question: HashMap<&str, Vec<Given>> = HashMap::new();
    for (&attempt, found) in &data.attempts {
        for &item in &found.items {
            let Some(question) = data.items.get(&item) else {
                continue;
            };
            let answer = normalize(extra.answer(attempt, item));
            let text = question.skill == "writing" || question.content.get("word_min").is_some();
            if !text && !answer.is_empty() {
                let list = by_question.entry(question.key.as_str()).or_default();
                list.push((attempt, item, answer));
            }
        }
    }
    by_question
}

/// What attempt `other` shares with the attempt reviewed: rare wrong
/// answers (its item and the reviewed one's) and wrong answers in all.
#[derive(Default)]
struct Shared {
    /// The rare wrong answers: the reviewed attempt's item and the other's.
    rare: Vec<(i64, i64)>,
    /// Wrong answers identical, rare or not.
    wrong: usize,
}

/// The attempts sharing wrong answers with the attempt reviewed.
fn shared(data: &Data, extra: &Extra) -> HashMap<i64, Shared> {
    let by_question = answers_by_question(data, extra);
    let mut found: HashMap<i64, Shared> = HashMap::new();
    for &item in &data.own().items {
        let (Some(question), Some(false)) =
            (data.items.get(&item), data.right_by_key(data.attempt, item))
        else {
            continue;
        };
        let Some(given) = by_question.get(question.key.as_str()) else {
            continue;
        };
        let mine = normalize(extra.answer(data.attempt, item));
        let same: Vec<&Given> = (given.iter())
            .filter(|(_, _, answer)| *answer == mine)
            .collect();
        let limit = (RARE_SHARE * count(given.len())).max(2.0);
        let rare = given.len() >= RARE_MIN_ANSWERED && count(same.len()) <= limit;
        for (other, other_item, _) in same.into_iter().filter(|(id, _, _)| *id != data.attempt) {
            let entry = found.entry(*other).or_default();
            entry.wrong += 1;
            if rare {
                entry.rare.push((item, *other_item));
            }
        }
    }
    found
}

/// When attempt `attempt` first answered `item`.
fn first_at(data: &Data, attempt: i64, item: i64) -> Option<i64> {
    (data.events(attempt).iter())
        .find(|event| event.kind == Kind::Answer && event.item_id == Some(item))
        .map(|event| event.at)
}

/// Rare wrong answers identical with another attempt, [`SHARED_MIN`] or
/// more: annul, with who answered first.
fn shared_rare_wrong(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    let mut pairs: Vec<(i64, Shared)> = (shared(data, extra).into_iter())
        .filter(|(_, shared)| shared.rare.len() >= SHARED_MIN)
        .collect();
    pairs.sort_by_key(|(other, shared)| (std::cmp::Reverse(shared.rare.len()), *other));
    for (other, found) in pairs {
        let first = (found.rare.iter())
            .filter_map(|(mine, theirs)| {
                Some(first_at(data, data.attempt, *mine)? < first_at(data, other, *theirs)?)
            })
            .collect::<Vec<bool>>();
        let own_first = first.iter().filter(|first| **first).count();
        let (student, name) = extra
            .students
            .get(&other)
            .map_or((0, ""), |(id, name)| (*id, name.as_str()));
        let test = data.attempts.get(&other).map_or(0, |found| found.test_id);
        let evidence = format!(
            "{} rare wrong answers (each given by at most a fifth of the attempts) identical \
             with {name} (student {student}, test {test}), {} identical wrong answers in all; \
             this student answered them first {own_first} of {} times. From {}.",
            found.rare.len(),
            found.wrong,
            first.len(),
            found
                .rare
                .first()
                .map_or_else(String::new, |(item, _)| data.question_name(*item)),
        );
        let numbers = [
            ("rare_wrong", count(found.rare.len())),
            ("wrong", count(found.wrong)),
            (
                "other_student_id",
                count(usize::try_from(student).unwrap_or(0)),
            ),
            ("answered_first", count(own_first)),
            ("compared", count(first.len())),
        ];
        let part = found
            .rare
            .first()
            .and_then(|(item, _)| section_of(data, *item));
        flags.push(Flag::new(
            "shared_rare_wrong",
            Tier::Annul,
            part,
            &numbers,
            evidence,
        ));
    }
}
