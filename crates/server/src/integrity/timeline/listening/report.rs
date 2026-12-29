//! The `listening` report of `behaviour_timeline`: each recording with its
//! play, each answer against its clues, the answers counted by their
//! moment against the recording's end, and the batches entered after it
//! (`report_listening` and `report_clues` of `review.py`).

use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Analysis, Answered, Group, LATE_AFTER_MS, Place, Play, analyse, guess_chance, signed_clock,
    unplayed::{self, Unplayed},
};
use crate::integrity::timeline::{
    Data,
    clock::{away_between, local_clock},
};

/// Fewest answers after the end, each soon after the one before, that
/// make a batch (`BATCH_LEAST`).
const BATCH_LEAST: usize = 3;

/// Most milliseconds between two answers of a batch (`BATCH_GAP`).
const BATCH_GAP_MS: i64 = 10_000;

/// Fewest answers a comparison of accuracy needs (`LEAST_COMPARED`).
const LEAST_COMPARED: usize = 3;

/// How much more accurate a batch must be than what it is compared with to
/// be a sign (`MORE_ACCURATE`).
const MORE_ACCURATE: f64 = 0.3;

/// Milliseconds before a batch in which a leave or no event is a sign
/// (`SILENCE`): the late boundary.
const SILENCE_MS: i64 = LATE_AFTER_MS;

/// The `listening` report.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Listening {
    /// Each recording with its play and its questions.
    pub recordings: Vec<Recording>,
    /// Per part, the answers counted: `before` (with the chance of the
    /// right choices by guessing), `during` (in time and far while it
    /// played), `right after` (60 s at most), `late` (61-120 s), `far
    /// after`; and the chance of the right `far` choices by guessing. Then
    /// `no start` (right, the chance of the right choices by guessing): the
    /// answers under a recording with no start, never placed.
    pub parts: Vec<String>,
    /// The same over the whole Listening paper.
    pub all: String,
    /// Runs of 3+ answers entered after a recording ended, 10 s apart at
    /// most, and whether each is a sign.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub batches: Vec<Batch>,
    /// The student's line: `during N, right after N, late N, far after N
    /// (before N)`, and `, no start N` when there are such answers.
    pub summary: String,
    /// Listening questions without clues: import them with
    /// `import_listening_clues`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_clue: Vec<String>,
}

/// A recording and its play.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Recording {
    /// Its asset id.
    pub recording: String,
    /// The first part it plays under.
    pub part: String,
    /// Its length, `m:ss`; none without clues.
    pub length: Option<String>,
    /// The local time its position was 0.
    pub started: Option<String>,
    /// How the start was found, or why it was not.
    pub how: &'static str,
    /// Plays started.
    pub plays: Option<i16>,
    /// The player's last phase.
    pub phase: Option<String>,
    /// Each question with clues, answered.
    pub questions: Vec<Question>,
    /// With no start (`how`), the questions answered under it anyway,
    /// `L8 right`: answered without hearing it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answered_no_start: Vec<String>,
}

/// A question's final answer against its clues.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Question {
    /// `L12`: its number in the Listening paper.
    pub question: String,
    /// Each clue: its hearing and start, `h1 1:13`.
    pub clues: String,
    /// The clue file's confidence in the clues' place.
    pub confidence: Option<String>,
    /// The final answer's moment of the recording, `3:05`.
    pub answer_at: String,
    /// Where it falls.
    pub place: Place,
    /// The seconds behind it, and another question's clue it came with.
    pub detail: String,
    /// Whether the key accepts it; none without marks.
    pub right: Option<bool>,
    /// Where the first answer fell, when it changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<Place>,
    /// Every answer's moment, when it changed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers_at: Vec<String>,
    /// A right answer that replaced a different one late: why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<&'static str>,
}

/// A batch entered after a recording ended.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Batch {
    /// Its recording.
    pub recording: String,
    /// Its questions in time order, `L3, L4, L5`.
    pub questions: String,
    /// Seconds after the end of its first and last answer.
    pub after_end_s: (i64, i64),
    /// Whether the questions come in their order.
    pub in_order: bool,
    /// How many are right, beside the student's own `in time` answers and
    /// the peers on the same items.
    pub compared: String,
    /// What makes it a sign; empty: not a sign by itself (notes on paper
    /// copied in look the same).
    pub signs: Vec<String>,
}

/// The `listening` report of `data.attempt`, limited to the recordings
/// that play under `part`.
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Listening {
    let analysis = analyse(data, data.attempt);
    let wanted = |play: &Play| part.is_none_or(|part| play.sections.contains(&part));
    let plays: Vec<&Play> = analysis.plays.iter().filter(|play| wanted(play)).collect();
    let answered: Vec<&Answered> = (analysis.answered.iter())
        .filter(|one| plays.iter().any(|play| play.items.contains(&one.item)))
        .collect();
    let no_start = unplayed::answered(data, &plays);
    let no_start: Vec<&Unplayed> = (no_start.iter())
        .filter(|one| part.is_none_or(|part| part == one.section))
        .collect();
    let mut sections: Vec<i64> = Vec::new();
    let all_sections =
        (answered.iter().map(|one| one.section)).chain(no_start.iter().map(|one| one.section));
    for section in all_sections {
        if !sections.contains(&section) && part.is_none_or(|part| part == section) {
            sections.push(section);
        }
    }
    let parts = (sections.iter())
        .map(|section| {
            let own: Vec<&Answered> = (answered.iter().copied())
                .filter(|one| one.section == *section)
                .collect();
            let unheard: Vec<&Unplayed> = (no_start.iter().copied())
                .filter(|one| one.section == *section)
                .collect();
            format!("{}: {}", data.part_name(*section), tally(&own, &unheard))
        })
        .collect();
    Listening {
        recordings: (plays.iter())
            .map(|play| recording(data, play, &analysis, &no_start))
            .collect(),
        parts,
        all: tally(&answered, &no_start),
        batches: batches_of(data, &answered),
        summary: summary(&answered, no_start.len()),
        no_clue: (analysis.no_clue.iter())
            .filter(|item| plays.iter().any(|play| play.items.contains(item)))
            .map(|item| data.question_name(*item))
            .collect(),
    }
}

/// The view of `play` with its answered questions, those with no start
/// among `no_start`.
fn recording(data: &Data, play: &Play, analysis: &Analysis, no_start: &[&Unplayed]) -> Recording {
    let questions = (analysis.answered.iter())
        .filter(|one| play.items.contains(&one.item))
        .map(|one| question(one, analysis))
        .collect();
    Recording {
        recording: play.recording.clone(),
        part: (play.sections.first()).map_or_else(String::new, |s| data.part_name(*s)),
        length: play.length.map(signed_clock),
        started: play.start.map(local_clock),
        how: play.how,
        plays: play.state.as_ref().map(|state| state.plays),
        phase: play.state.as_ref().map(|state| state.phase.clone()),
        questions,
        answered_no_start: (no_start.iter())
            .filter(|one| play.items.contains(&one.item))
            .map(|one| one.line())
            .collect(),
    }
}

/// The view of one answered question.
fn question(one: &Answered, analysis: &Analysis) -> Question {
    let clues = (one.heard.clues.iter())
        .map(|clue| format!("h{} {}", clue.hearing, signed_clock(clue.start)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut detail = one.place.1.clone();
    if one.place.0 != Place::InTime
        && let Some(other) = other_clue(one, analysis)
    {
        let _ = write!(detail, ", in time with L{other}'s clue");
    }
    let changed_answer = one.positions.len() > 1;
    Question {
        question: format!("L{}", one.heard.number),
        clues,
        confidence: one.heard.confidence.clone(),
        answer_at: signed_clock(one.position()),
        place: one.place.0,
        detail,
        right: one.right,
        first: changed_answer.then_some(one.first),
        answers_at: if changed_answer {
            one.positions.iter().map(|at| signed_clock(*at)).collect()
        } else {
            Vec::new()
        },
        changed: one.changed,
    }
}

/// Another question of the same recording whose clue the answer came in
/// time with: filled in as the recording went, or copied.
fn other_clue(one: &Answered, analysis: &Analysis) -> Option<i16> {
    let position = one.position();
    (analysis.answered.iter())
        .filter(|other| other.item != one.item && other.heard.recording == one.heard.recording)
        .find(|other| {
            (other.heard.clues.iter())
                .any(|clue| clue.start <= position && position <= clue.end + super::CLUE_WINDOW_MS)
        })
        .map(|other| other.heard.number)
}

/// The right choices among `answers` and the chance of them by guessing;
/// the written ones right apart (they cannot be guessed); none when none
/// is right.
fn guessed(answers: &[&Answered]) -> Option<String> {
    let choices: Vec<&&Answered> = answers.iter().filter(|one| one.heard.choices > 0).collect();
    let hits = choices.iter().filter(|one| one.right == Some(true)).count();
    let written = (answers.iter())
        .filter(|one| one.right == Some(true) && one.heard.choices == 0)
        .count();
    let mut parts = Vec::new();
    if hits > 0 {
        let chances: Vec<f64> = choices
            .iter()
            .map(|one| 1.0 / f64::from(one.heard.choices))
            .collect();
        let chance = guess_chance(&chances, hits);
        parts.push(format!(
            "{hits} of {} choices right: {} by guessing",
            choices.len(),
            percent(chance)
        ));
    }
    if written > 0 {
        parts.push(format!("{written} written right (not guessable)"));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// A probability as a percentage that keeps small ones readable.
#[must_use]
pub fn percent(chance: f64) -> String {
    if chance >= 0.001 {
        format!("{:.1}%", chance * 100.0)
    } else {
        format!("{:.2e}%", chance * 100.0)
    }
}

/// The groups after `before`, in order, with their names.
const GROUPS: [(Group, &str); 4] = [
    (Group::During, "during"),
    (Group::RightAfter, "right after"),
    (Group::Late, "late"),
    (Group::FarAfter, "far after"),
];

/// The answers counted by where they fall, with the chance of guessing the
/// `before` ones and the `far` ones (`tally` of `review.py`), then those
/// with no start.
fn tally(answers: &[&Answered], no_start: &[&Unplayed]) -> String {
    let before: Vec<&Answered> = answers
        .iter()
        .copied()
        .filter(|one| one.group() == Group::Before)
        .collect();
    let mut text = format!("before {}", before.len());
    if let Some(chance) = guessed(&before) {
        let _ = write!(text, " ({chance})");
    }
    for (group, name) in GROUPS {
        let found: Vec<&&Answered> = answers.iter().filter(|one| one.group() == group).collect();
        let _ = write!(text, ", {name} {}", found.len());
        if found.is_empty() {
            continue;
        }
        let right = found.iter().filter(|one| one.right == Some(true)).count();
        let _ = write!(text, " (right {right}");
        if group == Group::During {
            let in_time = found
                .iter()
                .filter(|one| one.place.0 == Place::InTime)
                .count();
            let _ = write!(text, "; in time {in_time}, far {}", found.len() - in_time);
        }
        text.push(')');
    }
    let far: Vec<&Answered> = answers
        .iter()
        .copied()
        .filter(|one| one.place.0 == Place::Far)
        .collect();
    if let Some(chance) = guessed(&far) {
        let _ = write!(text, "; far: {chance}");
    }
    if let Some(unheard) = unplayed::tally(no_start) {
        let _ = write!(text, "; {unheard}");
    }
    text
}

/// The student's line of the four groups and `before`, and the answers
/// with no start when there are any.
fn summary(answers: &[&Answered], no_start: usize) -> String {
    let count = |group: Group| answers.iter().filter(|one| one.group() == group).count();
    let groups: Vec<String> = (GROUPS.iter())
        .map(|(group, name)| format!("{name} {}", count(*group)))
        .collect();
    let mut line = format!("{} (before {})", groups.join(", "), count(Group::Before));
    if no_start > 0 {
        let _ = write!(line, ", no start {no_start}");
    }
    line
}

/// Every batch of `answers`, recording by recording, with its signs.
fn batches_of(data: &Data, answers: &[&Answered]) -> Vec<Batch> {
    let mut recordings: Vec<&str> = Vec::new();
    for one in answers {
        if !recordings.contains(&one.heard.recording.as_str()) {
            recordings.push(&one.heard.recording);
        }
    }
    let mut found = Vec::new();
    for recording in recordings {
        let own: Vec<&Answered> = (answers.iter().copied())
            .filter(|one| one.heard.recording == recording)
            .collect();
        for batch in batches(&own) {
            found.push(batch_view(data, &batch, answers));
        }
    }
    found
}

/// Runs of at least [`BATCH_LEAST`] answers after the recording's end, each
/// at most [`BATCH_GAP_MS`] after the one before, in time order.
#[must_use]
pub fn batches<'a>(answers: &[&'a Answered]) -> Vec<Vec<&'a Answered>> {
    let mut after: Vec<&Answered> = answers
        .iter()
        .copied()
        .filter(|one| one.after_end() > 0)
        .collect();
    after.sort_by_key(|one| one.position());
    let mut runs: Vec<Vec<&Answered>> = Vec::new();
    for one in after {
        match runs.last_mut() {
            Some(run)
                if run
                    .last()
                    .is_some_and(|last| one.position() - last.position() <= BATCH_GAP_MS) =>
            {
                run.push(one);
            }
            _ => runs.push(vec![one]),
        }
    }
    runs.retain(|run| run.len() >= BATCH_LEAST);
    runs
}

/// The view of `batch`, compared with the student's `own` answers.
fn batch_view(data: &Data, batch: &[&Answered], own: &[&Answered]) -> Batch {
    let numbers: Vec<i16> = batch.iter().map(|one| one.heard.number).collect();
    let in_order = numbers.is_sorted();
    let (compared, signs) = batch_signs(data, batch, own, in_order);
    let edge = |one: Option<&&Answered>| one.map_or(0, |one| super::seconds_up(one.after_end()));
    Batch {
        recording: batch
            .first()
            .map_or_else(String::new, |one| one.heard.recording.clone()),
        questions: (numbers.iter())
            .map(|n| format!("L{n}"))
            .collect::<Vec<_>>()
            .join(", "),
        after_end_s: (edge(batch.first()), edge(batch.last())),
        in_order,
        compared,
        signs,
    }
}

/// What `batch` is compared with, and what makes it a sign: much more
/// accurate than the student's own in-time answers (or, with too few of
/// them, than the peers on its items); out of question order; a leave or
/// minutes without an event right before it; answers changed after the
/// recording into right ones (`batch_signs` of `review.py`).
fn batch_signs(
    data: &Data,
    batch: &[&Answered],
    own: &[&Answered],
    in_order: bool,
) -> (String, Vec<String>) {
    let right = batch.iter().filter(|one| one.right == Some(true)).count();
    let in_time: Vec<&&Answered> = (own.iter())
        .filter(|one| one.place.0 == Place::InTime && one.right.is_some())
        .collect();
    let own_right = in_time.iter().filter(|one| one.right == Some(true)).count();
    let (peer_right, peer_marked) = (batch.iter())
        .filter_map(|one| data.peer_share(one.item))
        .fold((0, 0), |(right, of), share| {
            (right + share.right, of + share.of)
        });
    let share = |right: usize, of: usize| ratio(right, of);
    let mut signs = Vec::new();
    let batch_share = share(right, batch.len());
    if in_time.len() >= LEAST_COMPARED {
        if batch_share - share(own_right, in_time.len()) >= MORE_ACCURATE {
            signs.push("much more accurate than the student's own in-time answers".to_owned());
        }
    } else if peer_marked as usize >= LEAST_COMPARED
        && batch_share - share(peer_right as usize, peer_marked as usize) >= MORE_ACCURATE
    {
        signs.push(
            "much more accurate than the peers on these items (too few own answers in time)"
                .to_owned(),
        );
    }
    if !in_order {
        signs.push("out of question order".to_owned());
    }
    signs.extend(quiet_before(data, batch.first().map(|one| one.at)));
    let changed: Vec<String> = (batch.iter())
        .filter(|one| one.changed.is_some())
        .map(|one| format!("L{}", one.heard.number))
        .collect();
    if !changed.is_empty() {
        signs.push(format!(
            "changed after the recording into right answers: {}",
            changed.join(", ")
        ));
    }
    let compared = format!(
        "right {}; own in time right {}; peers on these items right {}",
        of_text(right, batch.len()),
        of_text(own_right, in_time.len()),
        of_text(peer_right as usize, peer_marked as usize)
    );
    (compared, signs)
}

/// A leave or minutes without an event right before `at`.
fn quiet_before(data: &Data, at: Option<i64>) -> Vec<String> {
    let Some(at) = at else {
        return Vec::new();
    };
    let events = data.events(data.attempt);
    let mut found = Vec::new();
    let away = away_between(events, at - SILENCE_MS, at);
    if away > 0 {
        found.push(format!(
            "away {} s in the 2:00 before it",
            super::seconds_up(away)
        ));
    }
    if let Some(earlier) = events.iter().rev().find(|event| event.at < at)
        && at - earlier.at >= SILENCE_MS
    {
        found.push(format!(
            "no event for {} before it",
            signed_clock(at - earlier.at)
        ));
    }
    found
}

/// `right` of `of` as a share; 0 of none.
fn ratio(right: usize, of: usize) -> f64 {
    let (Ok(right), Ok(of)) = (u32::try_from(right), u32::try_from(of)) else {
        return 0.0;
    };
    if of == 0 {
        0.0
    } else {
        f64::from(right) / f64::from(of)
    }
}

/// `right of of`, or `none`.
fn of_text(right: usize, of: usize) -> String {
    if of == 0 {
        "none".to_owned()
    } else {
        format!("{right} of {of}")
    }
}
