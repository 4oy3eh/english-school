//! `parts`: each part of the attempt with when it was first seen, its
//! visits and time on screen (with the time away), the pace of its first
//! answers and its marks against the peers (`report_parts` of
//! `review.py`).

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Share,
    clock::{away_between, clock_option, visits},
    seconds, tenth,
};
use crate::integrity::events::Kind;

/// Characters of an answer shown (`answer[:40]` of `review.py`).
pub const ANSWER_CHARS: usize = 40;

/// The parts of the attempt and the review screen.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Parts {
    /// Each part, in the exam's order.
    pub parts: Vec<PartLine>,
    /// The review screen's stays; none when the attempt has no moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<Stays>,
}

/// How often something was on screen and for how long.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Stays {
    /// Times it came on screen.
    pub visits: u32,
    /// Seconds on screen in all.
    pub on_screen_s: f64,
    /// Of them, seconds away (another tab or window).
    pub away_s: f64,
}

/// One part.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PartLine {
    /// The part's id (`part_id` of `student_work`, `part` of
    /// `flag_student`).
    pub part_id: i64,
    /// Its title.
    pub title: String,
    /// When it was first on screen, local; none when never seen.
    #[serde(serialize_with = "clock_option")]
    #[schemars(with = "Option<String>")]
    pub seen_at: Option<i64>,
    /// Its stays, from the moves; none when the attempt has no moves
    /// (before step 3.5b).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stays: Option<Stays>,
    /// Seconds from first seen to its first answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_answer_after_s: Option<f64>,
    /// Its question numbers in the order of their first answers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<i32>,
    /// Seconds between those first answers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps_s: Vec<f64>,
    /// Its questions.
    pub questions: Vec<QuestionLine>,
}

/// One question of a part.
#[derive(Debug, Serialize, JsonSchema)]
pub struct QuestionLine {
    /// Its number in the part, from 1.
    pub q: i32,
    /// The item's id.
    pub item_id: i64,
    /// Its marks now; none while not marked.
    pub awarded: Option<f64>,
    /// The most it can get; none when the paper was not sat.
    pub max: Option<f64>,
    /// How many peers got it right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peers_right: Option<Share>,
    /// The start of the student's answer: its first 40 characters, which
    /// the MCP tool fences as a student's text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
}

/// Every part of the attempt reviewed (with `part`, only that one).
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Parts {
    let own = data.own();
    let mut sections: Vec<i64> = Vec::new();
    for item in &own.items {
        let section = data.items.get(item).map(|found| found.section_id);
        if let Some(section) = section.filter(|section| !sections.contains(section)) {
            sections.push(section);
        }
    }
    let parts = (sections.into_iter())
        .filter(|section| part.is_none_or(|part| part == *section))
        .map(|section| part_line(data, section))
        .collect();
    let review = part.map_or_else(|| stays(data, None), |_| None);
    Parts { parts, review }
}

/// The stays of `section` (none: the review screen); none without moves.
fn stays(data: &Data, section: Option<i64>) -> Option<Stays> {
    let events = data.events(data.attempt);
    if !events.iter().any(|event| event.kind == Kind::Part) {
        return None;
    }
    let mine: Vec<(i64, i64)> = (visits(events).into_iter())
        .filter(|(shown, _, _)| *shown == section)
        .map(|(_, start, end)| (start, end))
        .collect();
    let total: i64 = mine.iter().map(|(start, end)| end - start).sum();
    let away: i64 = (mine.iter())
        .map(|(start, end)| away_between(events, *start, *end))
        .sum();
    Some(Stays {
        visits: u32::try_from(mine.len()).unwrap_or(u32::MAX),
        on_screen_s: tenth(seconds(total)),
        away_s: tenth(seconds(away)),
    })
}

/// One part's line (`part_lines` of `review.py`).
fn part_line(data: &Data, section: i64) -> PartLine {
    let own = data.own();
    let ids: Vec<i64> = (own.items.iter().copied())
        .filter(|item| {
            data.items
                .get(item)
                .is_some_and(|found| found.section_id == section)
        })
        .collect();
    let mut first: HashMap<i64, i64> = HashMap::new();
    for event in data.events(data.attempt) {
        if let (Kind::Answer, Some(item)) = (event.kind, event.item_id)
            && ids.contains(&item)
        {
            first.entry(item).or_insert(event.at);
        }
    }
    let mut order: Vec<(i64, i64)> = first.iter().map(|(item, at)| (*at, *item)).collect();
    order.sort_unstable();
    let seen = own.seen.get(&section).copied();
    let position = |item: i64| data.items.get(&item).map_or(0, |found| found.position + 1);
    PartLine {
        part_id: section,
        title: data.part_name(section),
        seen_at: seen,
        stays: stays(data, Some(section)),
        first_answer_after_s: (order.first().zip(seen))
            .map(|((at, _), seen)| tenth(seconds(at - seen))),
        order: order.iter().map(|(_, item)| position(*item)).collect(),
        gaps_s: (order.windows(2))
            .filter_map(|pair| pair.first().zip(pair.get(1)))
            .map(|((earlier, _), (later, _))| tenth(seconds(later - earlier)))
            .collect(),
        questions: (ids.iter())
            .map(|item| question_line(data, *item, position(*item)))
            .collect(),
    }
}

/// One question's line.
fn question_line(data: &Data, item: i64, q: i32) -> QuestionLine {
    let mark = data.own().marks.get(&item);
    let answer = (data.answers.get(&item)).filter(|answer| !answer.is_empty());
    QuestionLine {
        q,
        item_id: item,
        awarded: mark.and_then(|mark| mark.awarded),
        max: mark.map(|mark| mark.max),
        peers_right: data.peer_share(item),
        answer: answer.map(|answer| answer.chars().take(ANSWER_CHARS).collect()),
    }
}
