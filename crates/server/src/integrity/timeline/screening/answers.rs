//! How the answers came: fixed from wrong to right on a return to their
//! part (`fixed_on_return`), at a very even pace (`even_pace`), shifted
//! by one box (`shifted_answers`).

use std::collections::HashMap;

use super::{
    super::{Data, clock::visits, text::read_item},
    Extra, Flag, MIN_PEERS, Tier, count, first_answers,
    load::replay,
    median, mostly_right, present_s,
};
use crate::grading::normalize;

/// Questions fixed on a return that can make a suspicion …
const FIXES_MIN: usize = 3;

/// … when most changes on returns were fixes …
const FIXES_SHARE: f64 = 0.75;

/// … and more than this share of the peers fixed as many.
const FIXES_PEERS_QUANTILE: f64 = 0.9;

/// Fewest gaps between answers within a part for their evenness to mean
/// much.
const EVEN_MIN_GAPS: usize = 8;

/// Gaps whose standard deviation is under this share of their mean are
/// very even: people take longer on hard questions, a list copied does
/// not.
const EVEN_CV: f64 = 0.25;

/// Answers equal to a neighbour's key that make a shift …
const SHIFT_MIN: usize = 3;

/// … and this share of the neighbours with different keys.
const SHIFT_SHARE: f64 = 0.6;

/// Every check on the attempt `data.attempt`.
pub(super) fn check(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    fixed_on_return(data, extra, flags);
    even_pace(data, flags);
    shifted(data, extra, flags);
}

/// The read questions of `attempt` changed after the student first left
/// their part, and of them those changed to a right final answer: fixes
/// and changes. None without moves between parts.
fn fixes(data: &Data, extra: &Extra, attempt: i64) -> Option<(usize, usize)> {
    let found = data.attempts.get(&attempt)?;
    let mut left: HashMap<i64, i64> = HashMap::new();
    for (section, _, end) in visits(&found.events) {
        if let Some(section) = section {
            left.entry(section).or_insert(end);
        }
    }
    if left.is_empty() {
        return None;
    }
    let (mut fixed, mut changed) = (0, 0);
    for item in &found.items {
        let Some(&left_at) = (data.items.get(item))
            .filter(|found| read_item(found))
            .and_then(|found| left.get(&found.section_id))
        else {
            continue;
        };
        let saves = extra.saves(attempt, *item);
        let values = replay(saves);
        let before = (saves.iter().zip(&values))
            .take_while(|(save, _)| save.at <= left_at)
            .last()
            .map_or_else(String::new, |(_, value)| normalize(value));
        let last = values
            .last()
            .map_or_else(String::new, |value| normalize(value));
        if before.is_empty() || before == last {
            continue;
        }
        changed += 1;
        fixed += usize::from(data.right_by_key(attempt, *item) == Some(true));
    }
    Some((fixed, changed))
}

/// The value under which `share` of `values` lie (nearest rank).
fn quantile(values: &[f64], share: f64) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a rank within a few dozen peers"
    )]
    let rank = (share * count(sorted.len())).ceil() as usize;
    sorted.get(rank.saturating_sub(1)).copied()
}

/// Many answers fixed from wrong to right on returns, more than nearly
/// every peer: suspicion.
fn fixed_on_return(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    let Some((fixed, changed)) = fixes(data, extra, data.attempt) else {
        return;
    };
    let peers: Vec<f64> = (data.peers())
        .filter_map(|(id, _)| fixes(data, extra, *id))
        .map(|(fixed, _)| count(fixed))
        .collect();
    let Some(usual) = quantile(&peers, FIXES_PEERS_QUANTILE) else {
        return;
    };
    let share = count(fixed) / count(changed.max(1));
    if fixed < FIXES_MIN || share < FIXES_SHARE || peers.len() < MIN_PEERS || count(fixed) <= usual
    {
        return;
    }
    let evidence = format!(
        "Came back to parts and changed {changed} answers, {fixed} of them to the right one; 9 \
         in 10 of the {} peers fixed {usual:.0} or fewer: look at where the student went \
         before each return.",
        peers.len()
    );
    let numbers = [
        ("fixed", count(fixed)),
        ("changed", count(changed)),
        ("share", share),
        ("peers_p90", usual),
        ("peers_median", median(&peers).unwrap_or(0.0)),
    ];
    flags.push(Flag::new(
        "fixed_on_return",
        Tier::Suspicion,
        None,
        &numbers,
        evidence,
    ));
}

/// The gaps between first answers within one part of `attempt`, away
/// time left out, and the questions answered right and answered.
fn gaps(data: &Data, attempt: i64) -> (Vec<f64>, usize, usize) {
    let answers = first_answers(data, attempt);
    let section = |item: i64| data.items.get(&item).map(|found| found.section_id);
    let gaps = (answers.windows(2))
        .filter_map(|pair| pair.first().zip(pair.get(1)))
        .filter(|(first, second)| section(first.1) == section(second.1))
        .map(|(first, second)| present_s(data, attempt, first.0, second.0))
        .collect();
    let marked: Vec<bool> = (answers.iter())
        .filter_map(|(_, item)| data.right_by_key(attempt, *item))
        .collect();
    let right = marked.iter().filter(|right| **right).count();
    (gaps, right, marked.len())
}

/// The coefficient of variation of `values`: standard deviation over
/// mean; none for fewer than [`EVEN_MIN_GAPS`] or a mean of 0.
fn variation(values: &[f64]) -> Option<f64> {
    if values.len() < EVEN_MIN_GAPS {
        return None;
    }
    let mean = values.iter().sum::<f64>() / count(values.len());
    let variance = (values.iter())
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / count(values.len());
    (mean > f64::EPSILON).then(|| variance.sqrt() / mean)
}

/// Very even gaps between answers with nearly all right: suspicion.
fn even_pace(data: &Data, flags: &mut Vec<Flag>) {
    let (own, right, of) = gaps(data, data.attempt);
    let Some(cv) = variation(&own) else {
        return;
    };
    if cv >= EVEN_CV || !mostly_right(right, of) {
        return;
    }
    let peers: Vec<f64> = (data.peers())
        .filter_map(|(id, _)| variation(&gaps(data, *id).0))
        .collect();
    let mean = own.iter().sum::<f64>() / count(own.len());
    let peers_cv = median(&peers);
    let evidence = format!(
        "{} gaps between answers of {mean:.1} s on average varied only {:.0} % (peers' median \
         {}), with {right} of {of} right: answers copied from a list come at an even pace.",
        own.len(),
        cv * 100.0,
        peers_cv.map_or_else(|| "unknown".to_owned(), |cv| format!("{:.0} %", cv * 100.0)),
    );
    let numbers = [
        ("gaps", count(own.len())),
        ("mean_s", mean),
        ("cv", cv),
        ("peers_median_cv", peers_cv.unwrap_or(0.0)),
        ("right", count(right)),
        ("of", count(of)),
    ];
    flags.push(Flag::new(
        "even_pace",
        Tier::Suspicion,
        None,
        &numbers,
        evidence,
    ));
}

/// The key's answers of an item, normalized: its `correct` text or its
/// `accepted` list; empty when it has none (a toggle, a text).
pub(super) fn keys(content: &serde_json::Value) -> Vec<String> {
    if let Some(correct) = content.get("correct").and_then(|value| value.as_str()) {
        return vec![normalize(correct)];
    }
    (content.get("accepted").and_then(|value| value.as_array()))
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(normalize))
        .collect()
}

/// A question's keys and the student's answer, normalized.
type Keyed = (Vec<String>, String);

/// Per part of the attempt in order, its items with keys and the
/// student's answers.
fn keyed_parts(data: &Data, extra: &Extra) -> Vec<(i64, Vec<Keyed>)> {
    let mut parts: Vec<(i64, Vec<Keyed>)> = Vec::new();
    for item in &data.own().items {
        let Some(found) = data.items.get(item) else {
            continue;
        };
        let keyed = (
            keys(&found.content),
            normalize(extra.answer(data.attempt, *item)),
        );
        match parts.last_mut() {
            Some((section, list)) if *section == found.section_id => list.push(keyed),
            _ => parts.push((found.section_id, vec![keyed])),
        }
    }
    parts
}

/// Answers equal to the next question's key (forward) and to the one
/// before (backward), and the neighbours whose keys differ.
fn shifts(list: &[Keyed]) -> (usize, usize, usize) {
    let (mut forward, mut backward, mut pairs) = (0, 0, 0);
    for pair in list.windows(2) {
        let (Some((keys, answer)), Some((next_keys, next_answer))) = (pair.first(), pair.get(1))
        else {
            continue;
        };
        if keys.is_empty() || next_keys.is_empty() || keys.iter().any(|key| next_keys.contains(key))
        {
            continue;
        }
        pairs += 1;
        forward += usize::from(next_keys.contains(answer) && !keys.contains(answer));
        backward += usize::from(keys.contains(next_answer) && !next_keys.contains(next_answer));
    }
    (forward, backward, pairs)
}

/// Most answers of a part equal to the neighbouring question's key: the
/// answers written one box off; suspicion.
fn shifted(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    for (section, list) in keyed_parts(data, extra) {
        let (forward, backward, pairs) = shifts(&list);
        let shifted = forward.max(backward);
        if shifted < SHIFT_MIN || count(shifted) < SHIFT_SHARE * count(pairs) {
            continue;
        }
        let way = if forward >= backward {
            "the next"
        } else {
            "the previous"
        };
        let evidence = format!(
            "In {} {shifted} of {pairs} answers equal {way} question's key: written one box \
             off, as when answers are copied from a list.",
            data.part_name(section)
        );
        let numbers = [
            ("shifted", count(shifted)),
            ("pairs", count(pairs)),
            ("forward", count(forward)),
            ("backward", count(backward)),
        ];
        flags.push(Flag::new(
            "shifted_answers",
            Tier::Suspicion,
            Some(section),
            &numbers,
            evidence,
        ));
    }
}
