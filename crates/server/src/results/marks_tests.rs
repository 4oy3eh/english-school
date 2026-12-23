//! The marks of an attempt and its answer events (`marks.rs`).

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::marks::{
    Answer, ItemMark, LastEvent, Moments, SatItem, Teacher, answer_events, mark_items,
};
use crate::{
    exams::{content::Level, item::Item},
    grading::{Note, Role},
};

/// An item from its JSON.
fn item(fields: &Value) -> Item {
    serde_json::from_value(fields.clone()).unwrap()
}

/// A gap with the key `accepted`, worth 2 with `partial` worth 1.
fn gap(accepted: &str, partial: &str) -> Item {
    item(
        &json!({ "item_type": "gap_fill", "prompt": "p", "accepted": [accepted],
                  "partial": [partial], "points": 2 }),
    )
}

/// A writing task, `optional` or not.
fn writing(optional: bool) -> Item {
    item(
        &json!({ "item_type": "open_writing", "prompt": "Write.", "word_min": 25, "rubric": "r",
                  "optional": optional }),
    )
}

/// Answers by item id, each changed at `answered_ms`.
fn answers(pairs: &[(i64, &str, i64)]) -> HashMap<i64, Answer> {
    (pairs.iter())
        .map(|&(id, text, answered_ms)| {
            let answer = Answer {
                text: text.to_owned(),
                answered_ms,
            };
            (id, answer)
        })
        .collect()
}

/// Item `id` of section `section_id`.
const fn sat(id: i64, section_id: i64, item: &Item) -> SatItem<'_> {
    SatItem {
        id,
        section_id,
        item,
    }
}

/// The roles of `marks` in order.
fn roles(marks: &[ItemMark]) -> Vec<Option<Role>> {
    marks.iter().map(|mark| mark.choice).collect()
}

#[test]
fn every_item_is_marked_and_writing_waits_for_its_marks() {
    let (key, task) = (gap("Tuesday", "Tue"), writing(false));
    let items = [sat(1, 10, &key), sat(2, 10, &key), sat(3, 20, &task)];
    let given = answers(&[(1, "tuesday", 0), (3, "Dear Ann", 0)]);
    let marks = mark_items(
        &items,
        &given,
        Level::A2Key,
        &Teacher::default(),
        &HashMap::new(),
    );
    let given: Vec<_> = marks
        .iter()
        .map(|mark| (mark.item_id, mark.awarded, mark.max))
        .collect();
    assert_eq!(
        given,
        [(1, Some(2.0), 2.0), (2, Some(0.0), 2.0), (3, None, 5.0)]
    );
    assert_eq!(roles(&marks), [None, None, None]);
}

#[test]
fn the_optional_tasks_of_a_section_are_one_choose_one_group() {
    let (optional, required) = (writing(true), writing(false));
    let items = [
        sat(1, 10, &required),
        sat(2, 20, &optional),
        sat(3, 20, &optional),
        sat(4, 30, &optional),
    ];
    let written = answers(&[(3, "Dear Ann, …", 0)]);
    let marks = mark_items(
        &items,
        &written,
        Level::B1Preliminary,
        &Teacher::default(),
        &HashMap::new(),
    );
    let expected = [
        None,
        Some(Role::Unchosen),
        Some(Role::Counts),
        Some(Role::Counts),
    ];
    assert_eq!(roles(&marks), expected);
    let none_written = mark_items(
        &items,
        &answers(&[(2, "  ", 0)]),
        Level::B1Preliminary,
        &Teacher::default(),
        &HashMap::new(),
    );
    let expected = [
        None,
        Some(Role::Counts),
        Some(Role::Unchosen),
        Some(Role::Counts),
    ];
    assert_eq!(roles(&none_written), expected);
}

/// Section 10 first shown at 1 000 ms, the attempt started at 0, stopped
/// at 60 000, graded before at `graded_before`.
fn moments(graded_before: Option<i64>) -> Moments {
    Moments {
        started: 0,
        first_seen: HashMap::from([(10, 1_000)]),
        stopped: 60_000,
        graded_before,
    }
}

#[test]
fn an_event_per_answer_marked_by_the_key_with_its_times() {
    let (key, task) = (gap("Tuesday", "Tue"), writing(false));
    let items = [
        sat(1, 10, &key),
        sat(2, 10, &key),
        sat(3, 20, &key),
        sat(4, 10, &key),
        sat(5, 10, &task),
    ];
    let given = answers(&[
        (1, "Tuesday", 5_000),
        (2, "Tue", 6_000),
        (3, "Monday", 7_000),
        (4, " ", 8_000),
        (5, "Dear Ann", 9_000),
    ]);
    let marks = mark_items(
        &items,
        &given,
        Level::A2Key,
        &Teacher::default(),
        &HashMap::new(),
    );
    assert_eq!(marks.get(1).and_then(|mark| mark.note), Some(Note::Partial));
    let events = answer_events(&items, &marks, &given, &moments(None), &HashMap::new());
    let seen: Vec<_> = (events.iter())
        .map(|event| {
            (
                event.item_id,
                event.correct,
                event.response_ms,
                event.total_ms,
            )
        })
        .collect();
    // A partial answer is not correct; section 20 was never reported shown,
    // so its times run from the start; a blank and the writing have none.
    assert_eq!(
        seen,
        [
            (1, true, 4_000, 59_000),
            (2, false, 5_000, 59_000),
            (3, false, 7_000, 60_000)
        ]
    );
    assert_eq!(events.first().map(|event| event.answered_ms), Some(5_000));
}

#[test]
fn a_second_grading_has_events_only_for_answers_changed_since_the_first() {
    let key = gap("Tuesday", "Tue");
    let items = [sat(1, 10, &key), sat(2, 10, &key)];
    let given = answers(&[(1, "Tuesday", 5_000), (2, "Tuesday", 90_000)]);
    let marks = mark_items(
        &items,
        &given,
        Level::A2Key,
        &Teacher::default(),
        &HashMap::new(),
    );
    // Item 1's answer got its event at the first grading.
    let last = HashMap::from([(
        1,
        LastEvent {
            id: 7,
            correct: true,
        },
    )]);
    let events = answer_events(&items, &marks, &given, &moments(Some(70_000)), &last);
    let changed: Vec<_> = events.iter().map(|event| event.item_id).collect();
    assert_eq!(changed, [2]);
}

#[test]
fn a_blank_task_for_a_person_gets_nothing_without_waiting() {
    let task = writing(false);
    let items = [sat(1, 10, &task)];
    let marks = mark_items(
        &items,
        &answers(&[(1, " ", 0)]),
        Level::A2Key,
        &Teacher::default(),
        &HashMap::new(),
    );
    let given: Vec<_> = (marks.iter())
        .map(|mark| (mark.awarded, mark.by_key, mark.note))
        .collect();
    assert_eq!(given, [(Some(0.0), None, Some(Note::Blank))]);
}

#[test]
fn the_teachers_marks_count_over_the_keys_and_decide_the_task_that_counts() {
    let (key, optional) = (gap("Tuesday", "Tue"), writing(true));
    let items = [
        sat(1, 10, &key),
        sat(2, 20, &optional),
        sat(3, 20, &optional),
    ];
    let given = answers(&[(1, "Thursday", 0), (2, "Dear Ann", 0), (3, "Dear Bob", 0)]);
    let teacher = Teacher {
        marks: HashMap::from([(1, 2.0), (2, 3.0), (3, 4.0)]),
        picks: HashSet::new(),
    };
    let marks = mark_items(
        &items,
        &given,
        Level::B1Preliminary,
        &teacher,
        &HashMap::new(),
    );
    let given_marks: Vec<_> = (marks.iter())
        .map(|mark| (mark.awarded, mark.by_key))
        .collect();
    assert_eq!(
        given_marks,
        [(Some(2.0), Some(0.0)), (Some(3.0), None), (Some(4.0), None)]
    );
    assert_eq!(roles(&marks), [None, Some(Role::Extra), Some(Role::Counts)]);
    let picked = Teacher {
        picks: HashSet::from([2]),
        ..teacher
    };
    let marks = mark_items(
        &items,
        &given,
        Level::B1Preliminary,
        &picked,
        &HashMap::new(),
    );
    assert_eq!(roles(&marks), [None, Some(Role::Counts), Some(Role::Extra)]);
}

#[test]
fn a_mark_that_turns_an_unchanged_answer_right_replaces_its_last_event() {
    let (key, task) = (gap("Tuesday", "Tue"), writing(false));
    let items = [sat(1, 10, &key), sat(2, 10, &key), sat(3, 10, &task)];
    let given = answers(&[
        (1, "Thursday", 5_000),
        (2, "Monday", 6_000),
        (3, "Dear Ann", 7_000),
    ]);
    let teacher = Teacher {
        marks: HashMap::from([(1, 2.0), (3, 5.0)]),
        picks: HashSet::new(),
    };
    let marks = mark_items(&items, &given, Level::A2Key, &teacher, &HashMap::new());
    let last = HashMap::from([
        (
            1,
            LastEvent {
                id: 41,
                correct: false,
            },
        ),
        (
            2,
            LastEvent {
                id: 42,
                correct: false,
            },
        ),
    ]);
    let events = answer_events(&items, &marks, &given, &moments(Some(70_000)), &last);
    let seen: Vec<_> = (events.iter())
        .map(|event| (event.item_id, event.correct, event.replaces))
        .collect();
    // Item 2 is still wrong: nothing new; the writing gets its first event.
    assert_eq!(seen, [(1, true, Some(41)), (3, true, None)]);
}
