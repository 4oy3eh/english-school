//! Silence with the test on screen: a part opened and nothing happening,
//! then nearly all right (`silent_part`); a silence followed by a run of
//! right answers (`burst_after_silence`). A photo of the screen and an
//! AI's answers on a phone look like this and leave no event: the page
//! never lost focus.

use super::{
    super::{Data, Placed, local_clock, text::read_item},
    Flag, Tier, count, first_answers, mostly_right, present_s,
};
use crate::integrity::events::Kind;

/// Seconds with no event at all (no scrolling either) after a part was
/// opened, before its first answer, that make a suspicion when the part
/// is then nearly all right.
const PART_SILENCE_S: f64 = 60.0;

/// Fewest read questions of a part for "nearly all right" to mean much.
const PART_MIN_QUESTIONS: usize = 3;

/// Seconds with no event at all, the student on the test, before a burst
/// (the skill: "no event for minutes").
const BURST_SILENCE_S: f64 = 120.0;

/// Most seconds between the answers of a burst, and from the silence's
/// end to its first answer: too little to look for each answer in a text.
const BURST_GAP_S: f64 = 10.0;

/// Fewest first answers in a burst …
const BURST_MIN: usize = 5;

/// … of which at most this many wrong.
const BURST_MAX_WRONG: usize = 1;

/// Share of peers right under which a question is a hard one.
const HARD: f64 = 0.5;

/// Both checks on the attempt `data.attempt`.
pub(super) fn check(data: &Data, flags: &mut Vec<Flag>) {
    silent_parts(data, flags);
    burst(data, flags);
}

/// The longest stretch between two events of `events` within
/// `start`..=`end` with the student on the test, in seconds.
fn longest_silence(data: &Data, events: &[Placed], start: i64, end: i64) -> f64 {
    let inside: Vec<i64> = (events.iter())
        .map(|event| event.at)
        .filter(|at| (start..=end).contains(at))
        .collect();
    (inside.windows(2))
        .filter_map(|pair| pair.first().zip(pair.get(1)))
        .map(|(from, to)| present_s(data, data.attempt, *from, *to))
        .fold(0.0, f64::max)
}

/// Each read part opened and silent for [`PART_SILENCE_S`] before its
/// first answer, then nearly all right: suspicion.
fn silent_parts(data: &Data, flags: &mut Vec<Flag>) {
    let mut sections: Vec<i64> = Vec::new();
    for item in &data.own().items {
        let section = data.items.get(item).filter(|found| read_item(found));
        if let Some(section) = section.map(|found| found.section_id)
            && !sections.contains(&section)
        {
            sections.push(section);
        }
    }
    flags.extend(
        sections
            .into_iter()
            .filter_map(|section| silent_part(data, section)),
    );
}

/// The flag of part `section` when it was opened and silent, then nearly
/// all right.
fn silent_part(data: &Data, section: i64) -> Option<Flag> {
    let events = data.events(data.attempt);
    let ids: Vec<i64> = (data.own().items.iter().copied())
        .filter(|item| (data.items.get(item)).is_some_and(|found| found.section_id == section))
        .collect();
    let opened = (events.iter())
        .find(|event| event.kind == Kind::Part && event.section_id == Some(section))?
        .at;
    let first = (events.iter())
        .find(|event| {
            event.kind == Kind::Answer && event.item_id.is_some_and(|item| ids.contains(&item))
        })?
        .at;
    let silence = longest_silence(data, events, opened, first);
    let right = (ids.iter())
        .filter(|item| data.right_by_key(data.attempt, **item) == Some(true))
        .count();
    if silence < PART_SILENCE_S || ids.len() < PART_MIN_QUESTIONS || !mostly_right(right, ids.len())
    {
        return None;
    }
    let evidence = format!(
        "{} opened at {}, then {silence:.0} s with no event (no scrolling), then {right} of {} \
         right: check the paragraphs on screen and the pace after.",
        data.part_name(section),
        local_clock(opened),
        ids.len()
    );
    let numbers = [
        ("silence_s", silence),
        ("right", count(right)),
        ("of", count(ids.len())),
    ];
    Some(Flag::new(
        "silent_part",
        Tier::Suspicion,
        Some(section),
        &numbers,
        evidence,
    ))
}

/// A run of first answers after a silence.
struct Burst {
    /// When the silence ended.
    after: i64,
    /// Its seconds.
    silence: f64,
    /// The answers: when and which.
    answers: Vec<(i64, i64)>,
}

/// The silences of [`BURST_SILENCE_S`] or more with the first answers
/// that follow each, every one within [`BURST_GAP_S`] of the one before.
fn bursts(data: &Data) -> Vec<Burst> {
    let events = data.events(data.attempt);
    let answers = first_answers(data, data.attempt);
    let mut found = Vec::new();
    for pair in events.windows(2) {
        let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let silence = present_s(data, data.attempt, from.at, to.at);
        if silence < BURST_SILENCE_S {
            continue;
        }
        let mut run: Vec<(i64, i64)> = Vec::new();
        let mut last = to.at;
        for &(at, item) in answers.iter().filter(|(at, _)| *at >= to.at) {
            if present_s(data, data.attempt, last, at) > BURST_GAP_S {
                break;
            }
            run.push((at, item));
            last = at;
        }
        found.push(Burst {
            after: to.at,
            silence,
            answers: run,
        });
    }
    found
}

/// A silence, then [`BURST_MIN`] first answers or more close together with
/// at most [`BURST_MAX_WRONG`] wrong: annul. The longest such burst.
fn burst(data: &Data, flags: &mut Vec<Flag>) {
    let right_of = |item: i64| data.right_by_key(data.attempt, item);
    let best = (bursts(data).into_iter())
        .filter(|burst| {
            let wrong = (burst.answers.iter())
                .filter(|(_, item)| right_of(*item) == Some(false))
                .count();
            burst.answers.len() >= BURST_MIN && wrong <= BURST_MAX_WRONG
        })
        .max_by_key(|burst| burst.answers.len());
    let Some(best) = best else {
        return;
    };
    let right = (best.answers.iter())
        .filter(|(_, item)| right_of(*item) == Some(true))
        .count();
    let hard_right = (best.answers.iter())
        .filter(|(_, item)| right_of(*item) == Some(true))
        .filter(|(_, item)| {
            data.peer_share(*item)
                .is_some_and(|share| count(share.right as usize) < HARD * count(share.of as usize))
        })
        .count();
    let span = (best.answers.first().zip(best.answers.last())).map_or(0.0, |(first, last)| {
        present_s(data, data.attempt, first.0, last.0)
    });
    let first = best.answers.first().map_or(0, |(_, item)| *item);
    let evidence = format!(
        "{:.0} s with no event until {}, then {} first answers in {span:.0} s, {right} right \
         ({hard_right} of them questions most peers got wrong), starting at {}.",
        best.silence,
        local_clock(best.after),
        best.answers.len(),
        data.question_name(first),
    );
    let numbers = [
        ("silence_s", best.silence),
        ("answers", count(best.answers.len())),
        ("right", count(right)),
        ("hard_right", count(hard_right)),
        ("burst_s", span),
    ];
    let part = data.items.get(&first).map(|item| item.section_id);
    flags.push(Flag::new(
        "burst_after_silence",
        Tier::Annul,
        part,
        &numbers,
        evidence,
    ));
}
