//! Screening (`integrity_flags` of `docs/MCP.md`, group G): the signs an
//! attempt tripped, each with its tier and the numbers behind it, so a
//! review of a whole test reads a few lines per flagged attempt instead
//! of every attempt's events.
//!
//! Built on the timeline's reports (`away`, `returns`, `pace`) and its
//! clock; the extra it reads (every attempt's answers and saves, the
//! students) comes from [`load`]. A flag says "inspect": only the review
//! decides, and nothing here touches a mark.
//!
//! - `leaves`: leaves of the test and right answers right after a return;
//! - `inputs`: refused pastes and text that came in without typing;
//! - `silence`: a part opened and silent, then right; a burst after a
//!   silence;
//! - `parts`: pace and accuracy against the peers part by part, faster
//!   than a native reader, moves between parts;
//! - `answers`: fixes on a return, an even pace, answers shifted by one;
//! - `chance`: right beyond chance, rare wrong answers shared with another
//!   attempt;
//! - `writing`: a long text with no pause and no revising;
//! - `listening`: answers against their clues (before them, far after the
//!   recording, changed late) and a recording never played.

mod answers;
mod chance;
mod inputs;
mod leaves;
mod listening;
pub mod load;
mod parts;
mod silence;
mod writing;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::Serialize;

use super::{Data, clock::away_between, seconds, text::read_item};
use crate::integrity::events::Kind;

pub use load::{Extra, Revision, load_extra};

/// Fewest peers a comparison with them needs.
const MIN_PEERS: usize = 3;

/// Share of right answers that is "nearly all right" (the timeline's
/// `MOSTLY_RIGHT`).
const MOSTLY_RIGHT: f64 = 0.8;

/// How strong a flag is (the owner's two tiers, 2026-12-28).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// The student is under suspicion: dig further.
    Suspicion,
    /// A strong sign: the review annuls after ruling out false alarms (a
    /// lost connection, an allowed paste, a dark screen).
    Annul,
}

/// A sign an attempt tripped.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Flag {
    /// Which sign, such as `refused_paste`.
    pub code: &'static str,
    /// Its tier.
    pub tier: Tier,
    /// The part it is in (`part_id` of `student_work`); none for the
    /// whole attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_id: Option<i64>,
    /// The numbers behind it.
    pub numbers: BTreeMap<String, f64>,
    /// What was found, in one line.
    pub evidence: String,
    /// The student's texts it rests on (refused pastes), cut; fenced by
    /// the tool.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<String>,
}

impl Flag {
    /// A flag `code` of `tier` in `part_id` with `numbers` and `evidence`.
    fn new(
        code: &'static str,
        tier: Tier,
        part_id: Option<i64>,
        numbers: &[(&str, f64)],
        evidence: String,
    ) -> Self {
        Self {
            code,
            tier,
            part_id,
            numbers: (numbers.iter())
                .map(|(name, value)| ((*name).to_owned(), round2(*value)))
                .collect(),
            evidence,
            texts: Vec::new(),
        }
    }
}

/// Every sign the attempt `data.attempt` tripped, annul first.
#[must_use]
pub fn screen(data: &Data, extra: &Extra) -> Vec<Flag> {
    let mut flags = Vec::new();
    leaves::check(data, &mut flags);
    inputs::check(data, extra, &mut flags);
    silence::check(data, &mut flags);
    parts::check(data, &mut flags);
    answers::check(data, extra, &mut flags);
    chance::check(data, extra, &mut flags);
    writing::check(data, extra, &mut flags);
    listening::check(data, &mut flags);
    flags.sort_by_key(|flag| std::cmp::Reverse(flag.tier));
    flags
}

/// `value` to two decimals.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// A count as a number of the answer.
#[expect(clippy::cast_precision_loss, reason = "counts of an attempt are small")]
fn count(value: usize) -> f64 {
    value as f64
}

/// The median of `values`; none when empty.
fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        length if length % 2 == 1 => sorted.get(middle).copied(),
        _ => Some((sorted.get(middle - 1)? + sorted.get(middle)?) / 2.0),
    }
}

/// Whether `right` of `of` is nearly all right.
fn mostly_right(right: usize, of: usize) -> bool {
    of > 0 && count(right) >= MOSTLY_RIGHT * count(of)
}

/// The first answer of each question of `attempt` read on screen (not
/// Listening, not Writing): when and which, in time order.
fn first_answers(data: &Data, attempt: i64) -> Vec<(i64, i64)> {
    let mut seen: HashMap<i64, i64> = HashMap::new();
    for event in data.events(attempt) {
        if let (Kind::Answer, Some(item)) = (event.kind, event.item_id)
            && data.items.get(&item).is_some_and(read_item)
        {
            seen.entry(item).or_insert(event.at);
        }
    }
    let mut found: Vec<(i64, i64)> = seen.into_iter().map(|(item, at)| (at, item)).collect();
    found.sort_unstable();
    found
}

/// Seconds from `start` to `end` of `attempt` while the student was on
/// the test (away time left out).
fn present_s(data: &Data, attempt: i64, start: i64, end: i64) -> f64 {
    seconds(end - start - away_between(data.events(attempt), start, end))
}

/// The part (section) of item `item`.
fn section_of(data: &Data, item: i64) -> Option<i64> {
    data.items.get(&item).map(|found| found.section_id)
}
