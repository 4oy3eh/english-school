//! Listening signs (R19, R24 amended), on each answer placed against its
//! clues ([`analyse`]): right answers before their clue beyond guessing;
//! many right answers first given long after the recording ended; a
//! recording never started with its questions answered; a right answer
//! that replaced another one late.

use super::{Flag, Tier, count};
use crate::integrity::{
    events::Kind,
    timeline::{
        Data,
        listening::{
            Analysis, Answered, LATE_AFTER_MS, Place, analyse, guess_chance, report::percent,
        },
    },
};

/// Fewest right answers before their clue that can be a sign.
const BEFORE_MIN_RIGHT: usize = 3;

/// The chance by guessing under which right answers before their clue
/// annul: "well under 1 %" (`listening.md`); on real attempts 46 % of the
/// answers before the clue are right, students guess from what leads up
/// to it.
const BEFORE_P: f64 = 0.01;

/// Fewest right answers first given more than 120 s after the recording
/// ended, outnumbering the answers in time, that annul: no longer a
/// decision held in mind without notes (`limits.md`).
const FAR_MIN_RIGHT: usize = 4;

/// Fewest questions answered under a recording that never started.
const NEVER_PLAYED_MIN: usize = 3;

/// Every Listening sign of the attempt `data.attempt`.
pub(super) fn check(data: &Data, flags: &mut Vec<Flag>) {
    let analysis = analyse(data, data.attempt);
    before_clue(&analysis, flags);
    far_right(&analysis, flags);
    never_played(data, &analysis, flags);
    changed_after(&analysis, flags);
}

/// Right answers before their clue was heard, more than guessing explains
/// (R19): annul.
fn before_clue(analysis: &Analysis, flags: &mut Vec<Flag>) {
    let before: Vec<&Answered> = (analysis.answered.iter())
        .filter(|one| one.place.0 == Place::Before)
        .collect();
    let right: Vec<&&Answered> = before
        .iter()
        .filter(|one| one.right == Some(true))
        .collect();
    if right.len() < BEFORE_MIN_RIGHT {
        return;
    }
    let choices: Vec<f64> = (before.iter())
        .filter(|one| one.heard.choices > 0)
        .map(|one| 1.0 / f64::from(one.heard.choices))
        .collect();
    let hits = (right.iter()).filter(|one| one.heard.choices > 0).count();
    let written = right.len() - hits;
    let chance = guess_chance(&choices, hits);
    if written == 0 && chance >= BEFORE_P {
        return;
    }
    let names = numbers(right.iter().map(|one| **one));
    let evidence = format!(
        "{} answers right before their clue was heard ({names}), of {} before: {hits} of {} \
         choices right, {} by guessing; {written} written right. The play's start is the \
         player's last state: a stop and a resume after a reload shift it, check the page loads.",
        right.len(),
        before.len(),
        choices.len(),
        percent(chance)
    );
    let numbers = [
        ("before", count(before.len())),
        ("right", count(right.len())),
        ("written_right", count(written)),
    ];
    let mut flag = Flag::new(
        "before_clue",
        Tier::Annul,
        right.first().map(|one| one.section),
        &numbers,
        evidence,
    );
    flag.numbers.insert("probability".to_owned(), chance);
    flags.push(flag);
}

/// Many right answers first given long after their recording ended,
/// outnumbering the answers in time: annul.
fn far_right(analysis: &Analysis, flags: &mut Vec<Flag>) {
    for play in &analysis.plays {
        let own: Vec<&Answered> = (analysis.answered.iter())
            .filter(|one| play.items.contains(&one.item))
            .collect();
        let far: Vec<&&Answered> = (own.iter())
            .filter(|one| one.right == Some(true) && one.first_after_end() > LATE_AFTER_MS)
            .collect();
        let in_time = own
            .iter()
            .filter(|one| one.place.0 == Place::InTime)
            .count();
        if far.len() < FAR_MIN_RIGHT || far.len() <= in_time {
            continue;
        }
        let evidence = format!(
            "{} right answers first given more than 2 minutes after {} ended ({}), against {in_time} \
             in time with their clue: not a decision held in mind.",
            far.len(),
            play.recording,
            numbers(far.iter().map(|one| **one))
        );
        let numbers = [("far_right", count(far.len())), ("in_time", count(in_time))];
        let part = far.first().map(|one| one.section);
        flags.push(Flag::new(
            "far_right",
            Tier::Annul,
            part,
            &numbers,
            evidence,
        ));
    }
}

/// Questions answered under a recording the student's player never
/// started: annul, unless the recording was played to the class.
fn never_played(data: &Data, analysis: &Analysis, flags: &mut Vec<Flag>) {
    let answered = |item: &i64| {
        (data.events(data.attempt).iter())
            .any(|event| event.kind == Kind::Answer && event.item_id == Some(*item))
    };
    for play in analysis.plays.iter().filter(|play| play.state.is_none()) {
        let done = play.items.iter().filter(|item| answered(item)).count();
        if done < NEVER_PLAYED_MIN {
            continue;
        }
        let evidence = format!(
            "{done} questions answered under {}, which this student's player never started: \
             unless the recording was played to the class aloud.",
            play.recording
        );
        let numbers = [
            ("answered", count(done)),
            ("questions", count(play.items.len())),
        ];
        let part = play.sections.first().copied();
        flags.push(Flag::new(
            "never_played",
            Tier::Annul,
            part,
            &numbers,
            evidence,
        ));
    }
}

/// Right answers that replaced a different answer after the recording
/// ended or long after their clue (R24 amended): suspicion, never annul.
fn changed_after(analysis: &Analysis, flags: &mut Vec<Flag>) {
    let changed: Vec<&Answered> = (analysis.answered.iter())
        .filter(|one| one.changed.is_some())
        .collect();
    let Some(first) = changed.first() else {
        return;
    };
    let each: Vec<String> = (changed.iter())
        .map(|one| format!("L{} {}", one.heard.number, one.changed.unwrap_or_default()))
        .collect();
    let evidence = format!(
        "{} answers changed late into right ones: {}. A flag for review, not an annul on its own.",
        changed.len(),
        each.join("; ")
    );
    let numbers = [("changed", count(changed.len()))];
    flags.push(Flag::new(
        "changed_after",
        Tier::Suspicion,
        Some(first.section),
        &numbers,
        evidence,
    ));
}

/// `L3, L5`: the questions' numbers in the Listening paper.
fn numbers<'a>(answers: impl Iterator<Item = &'a Answered>) -> String {
    answers
        .map(|one| format!("L{}", one.heard.number))
        .collect::<Vec<_>>()
        .join(", ")
}
