//! Listening answers against their clues (`docs/MCP.md`, step 12): each
//! answer placed against the moments its answer is heard, as `review.py
//! listening` placed it with the content folder's clue file.
//!
//! - this module: the recordings an attempt played, when each play
//!   started, and each answer placed (`before` its first clue, `in time`
//!   with one, `far` from every clue), grouped by its moment against the
//!   recording's end;
//! - [`report`]: the `listening` report of `behaviour_timeline`;
//! - [`load`]: the clues, the players' states and the answers' saves.
//!
//! The clue times are the recording's own; a play's start is estimated
//! from the player's last state (`attempt_tracks`), so a stop and a resume
//! after a reload shift the earlier answers by the pause.

pub mod load;
pub mod report;
pub mod unplayed;

#[cfg(test)]
mod tests;

use std::{collections::HashMap, fmt::Write as _};

use schemars::JsonSchema;
use serde::Serialize;

use super::{Data, clock::Placed};
use crate::{grading::normalize, integrity::events::Kind};

/// Milliseconds after a clue's end an answer still counts as given with
/// it: students answer when the speaker finishes the extract (`CLUE_WINDOW`
/// of `review.py`; 30 s on 87 real attempts, 2026-12-28).
pub const CLUE_WINDOW_MS: i64 = 30_000;

/// Milliseconds after the recording's end an answer is still `right
/// after` it: a decision held in mind (`RIGHT_AFTER`, `limits.md`).
pub const RIGHT_AFTER_MS: i64 = 60_000;

/// Milliseconds after the recording's end an answer is `late`; later it is
/// `far after` (`LATE_AFTER`).
pub const LATE_AFTER_MS: i64 = 120_000;

/// A moment of a recording where a question's answer is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clue {
    /// 1 or 2; 0 when the clue file does not know which hearing.
    pub hearing: i16,
    /// Milliseconds of the recording.
    pub start: i64,
    /// Milliseconds of the recording.
    pub end: i64,
}

/// A Listening question's clues, matched to an item by what it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// The recording it plays under: its asset id.
    pub recording: String,
    /// The recording's length in milliseconds.
    pub length: i64,
    /// Its number in the clue file's Listening paper.
    pub number: i16,
    /// Options to choose from; 0 for a written answer.
    pub choices: i16,
    /// The clue file's `high`, `medium` or `low`.
    pub confidence: Option<String>,
    /// When its answer is heard, in time order.
    pub clues: Vec<Clue>,
}

/// A player's last state of a recording (`attempt_tracks`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackState {
    /// `playing`, `stopped`, `ended` or `skipped`.
    pub phase: String,
    /// How far the current play got, in milliseconds.
    pub position: i64,
    /// Plays started.
    pub plays: i16,
    /// When the state last changed, in milliseconds since the epoch.
    pub changed_at: i64,
}

/// An answer as it stood after one save (`answer_revisions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    /// When the server stored it, in milliseconds since the epoch.
    pub at: i64,
    /// The whole answer after it.
    pub text: String,
}

/// Where an answer falls against its question's clues.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Earlier than the first hearing's clue: known before it was heard.
    Before,
    /// From a clue's start to 30 s after its end.
    InTime,
    /// Decided later, with no clue of its own near.
    Far,
}

/// Where an answer falls against the recording's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Before its first clue.
    Before,
    /// While the recording played, or in time with a clue.
    During,
    /// Up to 60 s after the end.
    RightAfter,
    /// 61-120 s after the end.
    Late,
    /// More than 120 s after the end.
    FarAfter,
}

/// A recording of an attempt and its play.
#[derive(Clone, Debug)]
pub struct Play {
    /// Its asset id.
    pub recording: String,
    /// The parts it plays under, in order.
    pub sections: Vec<i64>,
    /// Its items, in the attempt's order.
    pub items: Vec<i64>,
    /// Its length from the clues; none without clues.
    pub length: Option<i64>,
    /// The player's last state; none: never started.
    pub state: Option<TrackState>,
    /// When its position was 0, in milliseconds since the epoch.
    pub start: Option<i64>,
    /// How the start was found, or why it was not.
    pub how: &'static str,
}

/// A Listening item's final answer placed against its clues.
#[derive(Clone, Debug)]
pub struct Answered {
    /// The item.
    pub item: i64,
    /// Its part.
    pub section: i64,
    /// Its question's clues.
    pub heard: Heard,
    /// Where the final answer falls, and the detail in words.
    pub place: (Place, String),
    /// Where the first answer fell.
    pub first: Place,
    /// Whether the key accepts the final answer; none without marks.
    pub right: Option<bool>,
    /// When the final answer was given, in milliseconds since the epoch.
    pub at: i64,
    /// Every answer's milliseconds of the recording, in order.
    pub positions: Vec<i64>,
    /// A right answer that replaced a different one late: why.
    pub changed: Option<&'static str>,
}

impl Answered {
    /// Milliseconds of the recording of the final answer.
    #[must_use]
    pub fn position(&self) -> i64 {
        self.positions.last().copied().unwrap_or_default()
    }

    /// Milliseconds after the recording's end of the final answer,
    /// negative while it played.
    #[must_use]
    pub fn after_end(&self) -> i64 {
        self.position() - self.heard.length
    }

    /// Milliseconds after the recording's end of the first answer.
    #[must_use]
    pub fn first_after_end(&self) -> i64 {
        self.positions.first().copied().unwrap_or_default() - self.heard.length
    }

    /// Where the final answer falls against the recording's end: an answer
    /// in time with a clue counts as during, even a few seconds after the
    /// end (`Placed.group` of `review.py`).
    #[must_use]
    pub fn group(&self) -> Group {
        let after = self.after_end();
        match self.place.0 {
            Place::Before => Group::Before,
            Place::InTime => Group::During,
            Place::Far if after <= 0 => Group::During,
            Place::Far if after <= RIGHT_AFTER_MS => Group::RightAfter,
            Place::Far if after <= LATE_AFTER_MS => Group::Late,
            Place::Far => Group::FarAfter,
        }
    }
}

/// Everything about the Listening of one attempt.
#[derive(Clone, Debug, Default)]
pub struct Analysis {
    /// Each recording played under its parts, in the attempt's order.
    pub plays: Vec<Play>,
    /// Each answered item with clues, placed.
    pub answered: Vec<Answered>,
    /// Listening items with no clues.
    pub no_clue: Vec<i64>,
}

/// The Listening of attempt `attempt`: its recordings, their plays and
/// every answer with clues placed.
#[must_use]
pub fn analyse(data: &Data, attempt: i64) -> Analysis {
    let mut analysis = Analysis::default();
    let Some(found) = data.attempts.get(&attempt) else {
        return analysis;
    };
    for mut play in plays(data, attempt) {
        let state = found.tracks.get(&play.recording).cloned();
        play.length = (play.items.iter())
            .find_map(|item| data.heard.get(item))
            .map(|heard| heard.length);
        (play.start, play.how) = play_start(state.as_ref(), play.length);
        play.state = state;
        for &item in &play.items {
            match (data.heard.get(&item), play.start) {
                (None, _) => analysis.no_clue.push(item),
                (Some(heard), Some(start)) => {
                    if let Some(placed) = place_item(data, attempt, item, heard, start) {
                        analysis.answered.push(placed);
                    }
                }
                (Some(_), None) => {}
            }
        }
        analysis.plays.push(play);
    }
    analysis
}

/// The recordings of attempt `attempt`'s Listening, each with its parts and
/// items, in the attempt's order: a part that starts a recording opens a
/// play, a Listening part without one continues the play before it.
#[must_use]
pub fn plays(data: &Data, attempt: i64) -> Vec<Play> {
    let mut found: Vec<Play> = Vec::new();
    let items = data.attempts.get(&attempt).map_or(&[][..], |a| &a.items);
    for &item in items {
        let Some(question) = data.items.get(&item).filter(|i| i.skill == "listening") else {
            continue;
        };
        let section = question.section_id;
        let opens = data.recordings.get(&section);
        let new_part = found
            .last()
            .is_none_or(|play| !play.sections.contains(&section));
        if let (true, Some(recording)) = (new_part, opens)
            && found.last().is_none_or(|play| play.recording != *recording)
        {
            found.push(Play {
                recording: recording.clone(),
                sections: Vec::new(),
                items: Vec::new(),
                length: None,
                state: None,
                start: None,
                how: "",
            });
        }
        if let Some(play) = found.last_mut() {
            if !play.sections.contains(&section) {
                play.sections.push(section);
            }
            play.items.push(item);
        }
    }
    found
}

/// When a play's position was 0, from the player's last state, and how
/// (`track_start` of `review.py`): while playing or stopped, the change
/// minus the position; once ended, the end minus the recording's length,
/// no stop assumed.
#[must_use]
pub fn play_start(state: Option<&TrackState>, length: Option<i64>) -> (Option<i64>, &'static str) {
    let Some(state) = state else {
        return (None, "never played");
    };
    match (state.phase.as_str(), length) {
        ("playing" | "stopped", _) => (
            Some(state.changed_at - state.position),
            "the player's last change minus its position",
        ),
        ("ended", Some(length)) => (
            Some(state.changed_at - length),
            "its end minus the recording's length, no stop assumed",
        ),
        ("ended", None) => (None, "ended; its length is unknown without clues"),
        _ => (None, "skipped after load errors"),
    }
}

/// Item `item`'s answers placed against `heard`'s clues, the recording's
/// position 0 at `start`; none when it was never answered.
fn place_item(data: &Data, attempt: i64, item: i64, heard: &Heard, start: i64) -> Option<Answered> {
    let times: Vec<i64> = (data.events(attempt).iter())
        .filter(|event| event.kind == Kind::Answer && event.item_id == Some(item))
        .map(|event: &Placed| event.at)
        .collect();
    let (&first, &last) = (times.first()?, times.last()?);
    let positions: Vec<i64> = times.iter().map(|at| at - start).collect();
    let place = place_answer(last - start, heard);
    let right = data.right_by_key(attempt, item);
    let saves = (data.attempts.get(&attempt))
        .and_then(|found| found.saves.get(&item))
        .map_or(&[][..], Vec::as_slice);
    let changed = (right == Some(true))
        .then(|| changed_late(saves, heard, start))
        .flatten();
    Some(Answered {
        item,
        section: data.items.get(&item).map_or(0, |found| found.section_id),
        heard: heard.clone(),
        place,
        first: place_answer(first - start, heard).0,
        right,
        at: last,
        positions,
        changed,
    })
}

/// Where an answer at `position` milliseconds of the recording falls
/// against `heard`'s clues, with the detail (`place_answer` of
/// `review.py`).
#[must_use]
pub fn place_answer(position: i64, heard: &Heard) -> (Place, String) {
    let clues = &heard.clues;
    let first = (clues.iter().filter(|clue| clue.hearing == 1))
        .map(|clue| clue.start)
        .min()
        .or_else(|| clues.iter().map(|clue| clue.start).min())
        .unwrap_or_default();
    if position < first {
        let early = seconds_up(first - position);
        return (
            Place::Before,
            format!("{early} s before the first hearing's clue"),
        );
    }
    if let Some(clue) =
        (clues.iter()).find(|clue| clue.start <= position && position <= clue.end + CLUE_WINDOW_MS)
    {
        let after = (position - clue.start + 500) / 1000;
        return (Place::InTime, format!("h{} +{after} s", clue.hearing));
    }
    let last = (clues.iter().filter(|clue| clue.end <= position)).max_by_key(|clue| clue.end);
    let mut detail = last.map_or_else(String::new, |clue| {
        format!(
            "{} s after h{}'s clue",
            seconds_up(position - clue.end),
            clue.hearing
        )
    });
    if position > heard.length {
        let ended = seconds_up(position - heard.length);
        let _ = write!(detail, ", {ended} s after the recording ended");
    }
    (Place::Far, detail)
}

/// Why a right final answer counts as changed late (R24 amended): the
/// answer that stood when the recording ended was a different one, or a
/// different one was replaced more than 120 s after the last clue before
/// the change.
fn changed_late(saves: &[Save], heard: &Heard, start: i64) -> Option<&'static str> {
    let (last, earlier) = saves.split_last()?;
    let differs = |save: &Save| {
        let text = normalize(&save.text);
        !text.is_empty() && text != normalize(&last.text)
    };
    let end = start + heard.length;
    if last.at > end
        && earlier
            .iter()
            .rev()
            .find(|save| save.at <= end)
            .is_some_and(differs)
    {
        return Some("replaced after the recording ended");
    }
    let position = last.at - start;
    let clue_end = (heard.clues.iter().map(|clue| clue.end))
        .filter(|clue_end| *clue_end <= position)
        .max()?;
    let late = position - clue_end > LATE_AFTER_MS;
    (late && earlier.last().is_some_and(differs)).then_some("replaced long after its clue")
}

/// Milliseconds as whole seconds, rounded up.
#[must_use]
pub fn seconds_up(ms: i64) -> i64 {
    (ms + 999).div_euclid(1000)
}

/// Milliseconds as `m:ss`, with a sign before the recording's start.
#[must_use]
pub fn signed_clock(ms: i64) -> String {
    let sign = if ms < 0 { "-" } else { "" };
    let whole = ms.abs() / 1000;
    format!("{sign}{}:{:02}", whole / 60, whole % 60)
}

/// The chance of `right` or more right answers by guessing alone, each
/// answer right with its own chance (Poisson binomial tail; `guess_chance`
/// of `review.py`).
#[must_use]
pub fn guess_chance(chances: &[f64], right: usize) -> f64 {
    let mut spread = vec![1.0];
    for chance in chances {
        let mut next = vec![0.0; spread.len() + 1];
        for (hits, share) in spread.iter().enumerate() {
            if let Some(stay) = next.get_mut(hits) {
                *stay += share * (1.0 - chance);
            }
            if let Some(moved) = next.get_mut(hits + 1) {
                *moved += share * chance;
            }
        }
        spread = next;
    }
    spread.iter().skip(right).sum::<f64>().min(1.0)
}

impl Data {
    /// `L12`: a question's number in the Listening paper of its clues, else
    /// its name.
    #[must_use]
    pub fn listening_name(&self, item: i64) -> String {
        self.heard.get(&item).map_or_else(
            || self.question_name(item),
            |heard| format!("L{}", heard.number),
        )
    }
}

/// The state of every attempt's players, by recording, read by [`load`].
pub type Tracks = HashMap<String, TrackState>;
