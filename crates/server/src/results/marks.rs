//! The marks of an attempt and its answer events, as pure functions of the
//! items sat, the answers and their times, so they are tested without a
//! database (`marks_tests.rs`).

use std::collections::HashMap;

use crate::{
    exams::{content::Level, item::Item},
    grading::{self, Note, Role, Task, choose_one},
};

/// An item of a paper sat.
#[derive(Debug, Clone, Copy)]
pub struct SatItem<'a> {
    /// Item id.
    pub id: i64,
    /// Its section.
    pub section_id: i64,
    /// The question and its key.
    pub item: &'a Item,
}

/// A saved answer.
#[derive(Debug, Clone)]
pub struct Answer {
    /// What the student left.
    pub text: String,
    /// When it last changed, in milliseconds since the epoch.
    pub answered_ms: i64,
}

/// The marks of one item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemMark {
    /// Item id.
    pub item_id: i64,
    /// Marks given; `None` while a person has to mark it.
    pub awarded: Option<f64>,
    /// Marks of a fully right answer.
    pub max: f64,
    /// Why, when it is not plain right or wrong.
    pub note: Option<Note>,
    /// Its role in a "choose one" group.
    pub choice: Option<Role>,
}

/// The marks of every item of `items` (in order) for `answers` by item
/// id, at `level`. The optional writing tasks of one section are a "choose
/// one" group: each gets its role.
#[must_use]
pub fn mark_items(
    items: &[SatItem<'_>],
    answers: &HashMap<i64, Answer>,
    level: Level,
) -> Vec<ItemMark> {
    let text = |id: i64| answers.get(&id).map_or("", |answer| answer.text.as_str());
    let mut marks: Vec<ItemMark> = (items.iter())
        .map(|sat| {
            let mark = grading::grade(sat.item, text(sat.id), level);
            ItemMark {
                item_id: sat.id,
                awarded: mark.map(|mark| mark.awarded),
                max: mark.map_or_else(|| f64::from(sat.item.points()), |mark| mark.max),
                note: mark.and_then(|mark| mark.note),
                choice: None,
            }
        })
        .collect();
    for group in choice_groups(items) {
        let tasks: Vec<Task> = (group.iter())
            .filter_map(|&index| marks.get(index))
            .map(|mark| Task {
                written: !text(mark.item_id).trim().is_empty(),
                mark: mark.awarded,
            })
            .collect();
        for (&index, role) in group.iter().zip(choose_one(&tasks)) {
            if let Some(mark) = marks.get_mut(index) {
                mark.choice = Some(role);
            }
        }
    }
    marks
}

/// The positions in `items` of each section's optional writing tasks, one
/// group per section that has any.
fn choice_groups(items: &[SatItem<'_>]) -> Vec<Vec<usize>> {
    let mut groups: Vec<(i64, Vec<usize>)> = Vec::new();
    for (index, sat) in items.iter().enumerate() {
        if !matches!(sat.item, Item::OpenWriting { optional: true, .. }) {
            continue;
        }
        match groups
            .iter_mut()
            .find(|(section, _)| *section == sat.section_id)
        {
            Some((_, group)) => group.push(index),
            None => groups.push((sat.section_id, vec![index])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

/// The moments an answer event is measured from and to, each in
/// milliseconds since the epoch.
#[derive(Debug, Clone)]
pub struct Moments {
    /// When the attempt started.
    pub started: i64,
    /// When each section was first on the student's screen.
    pub first_seen: HashMap<i64, i64>,
    /// When the time stopped.
    pub stopped: i64,
    /// When the attempt was last graded before: answers not changed since
    /// then already have their events.
    pub graded_before: Option<i64>,
}

/// An answer event of an exam (domain rule 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerEvent {
    /// The item answered.
    pub item_id: i64,
    /// The answer.
    pub answer: String,
    /// Every mark given.
    pub correct: bool,
    /// From the section first shown to the last change of the answer.
    pub response_ms: i32,
    /// From the section first shown to the stop of the time.
    pub total_ms: i32,
    /// When the answer last changed, in milliseconds since the epoch.
    pub answered_ms: i64,
}

/// The events of `marks`: one per answer that is not blank, marked by the
/// key, and changed since the last grading. Writing, colouring and drawing
/// get theirs when they are marked. Times run from the section's first
/// showing, or from the attempt's start when it was never reported.
#[must_use]
pub fn answer_events(
    items: &[SatItem<'_>],
    marks: &[ItemMark],
    answers: &HashMap<i64, Answer>,
    moments: &Moments,
) -> Vec<AnswerEvent> {
    let sections: HashMap<i64, i64> = (items.iter()).map(|sat| (sat.id, sat.section_id)).collect();
    let since = |answer: &Answer| (moments.graded_before).is_none_or(|ms| answer.answered_ms > ms);
    marks
        .iter()
        .filter_map(|mark| {
            let awarded = mark.awarded?;
            let answer = answers.get(&mark.item_id)?;
            if answer.text.trim().is_empty() || !since(answer) {
                return None;
            }
            let shown_ms = (sections.get(&mark.item_id))
                .and_then(|section| moments.first_seen.get(section))
                .copied()
                .unwrap_or(moments.started);
            Some(AnswerEvent {
                item_id: mark.item_id,
                answer: answer.text.clone(),
                correct: awarded >= mark.max,
                response_ms: span(shown_ms, answer.answered_ms),
                total_ms: span(shown_ms, moments.stopped),
                answered_ms: answer.answered_ms,
            })
        })
        .collect()
}

/// Milliseconds from `from` to `to`, at least 0 and at most `i32::MAX`.
fn span(from: i64, to: i64) -> i32 {
    i32::try_from(to.saturating_sub(from).max(0)).unwrap_or(i32::MAX)
}
