//! The old version's key word transformation tests
//! (`test_levels_b2_c2.py`).

use serde_json::{Value, json};

use super::super::{Mark, Note, grade};
use crate::exams::{content::Level, item::Item};

/// A key word transformation with the key word `IDEA` and `a good idea |
/// to go`, changed by `more`, read for `level`.
fn kwt(more: &Value, level: Level) -> Item {
    let mut fields = json!({
        "item_type": "key_word_transformation",
        "prompt": "I think we should go now.",
        "key_word": "IDEA",
        "gapped_sentence": "It would be ____ now.",
        "answers": [{ "part_a": ["a good idea"], "part_b": ["to go"] }],
    });
    if let (Some(fields), Some(more)) = (fields.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    let mut item: Item = serde_json::from_value(fields).unwrap();
    item.for_level(level);
    item
}

/// The marks of `answer` to `item` at `level`.
fn mark(item: &Item, answer: &str, level: Level) -> Mark {
    grade(item, answer, level).unwrap()
}

/// The marks given to `answer` to the default item at C1.
fn awarded(answer: &str) -> f64 {
    mark(
        &kwt(&json!({}), Level::C1Advanced),
        answer,
        Level::C1Advanced,
    )
    .awarded
}

#[test]
fn full_marks_ignore_case_and_punctuation() {
    let item = kwt(&json!({}), Level::C1Advanced);
    let full = Mark::new(2.0, 2.0, Some(Note::Halves { right: 2 }));
    assert_eq!(mark(&item, "A good IDEA, to go.", Level::C1Advanced), full);
}

#[test]
fn each_half_is_a_mark_and_spelling_counts() {
    assert_eq!(awarded("a good idea going").to_string(), "1");
    assert_eq!(awarded("a nice idea to go").to_string(), "1");
    assert_eq!(awarded("a good idea to goo").to_string(), "1");
    assert_eq!(awarded("an idea for going").to_string(), "0");
    let blank = mark(&kwt(&json!({}), Level::B2First), "", Level::B2First);
    assert_eq!(blank.note, Some(Note::Blank));
}

#[test]
fn outside_the_word_limits_scores_zero() {
    let six = json!({ "answers": [{ "part_a": ["be a good idea"], "part_b": ["to go"] }] });
    let within = kwt(&six, Level::C1Advanced);
    assert_eq!(
        mark(&within, "be a good idea to go", Level::C1Advanced)
            .awarded
            .to_string(),
        "2"
    );
    let beyond = kwt(&six, Level::B2First);
    let over = mark(&beyond, "be a good idea to go", Level::B2First);
    let note = Note::WordCount {
        count: 6,
        fewest: 2,
        most: 5,
    };
    assert_eq!(over, Mark::new(0.0, 2.0, Some(note)));
    let tiny = json!({ "answers": [{ "part_a": ["idea"], "part_b": ["now"] }] });
    let short = mark(
        &kwt(&tiny, Level::C2Proficiency),
        "idea",
        Level::C2Proficiency,
    );
    assert_eq!(short.awarded.to_string(), "0");
}

#[test]
fn the_key_word_must_be_there_unchanged() {
    let plans =
        json!({ "answers": [{ "part_a": ["a good idea", "a good plan"], "part_b": ["to go"] }] });
    let item = kwt(&plans, Level::C1Advanced);
    let missing = mark(&item, "a good plan to go", Level::C1Advanced);
    assert_eq!(missing.note, Some(Note::KeyWordMissing));
    assert_eq!(awarded("good ideas to go").to_string(), "0");
}

#[test]
fn a_contraction_holds_the_key_word_and_counts_in_full() {
    let not = json!({
        "key_word": "NOT", "gapped_sentence": "She ____ the party.",
        "answers": [{ "part_a": ["did not"], "part_b": ["want to go to"] }],
    });
    let over_limit = kwt(&not, Level::B2First);
    assert_eq!(
        mark(&over_limit, "didn't want to go to", Level::B2First)
            .awarded
            .to_string(),
        "0"
    );
    let inside_limit = kwt(&not, Level::C1Advanced);
    assert_eq!(
        mark(&inside_limit, "didn't want to go to", Level::C1Advanced)
            .awarded
            .to_string(),
        "2"
    );
    let short = json!({
        "key_word": "NOT", "gapped_sentence": "She ____ to go.",
        "answers": [{ "part_a": ["did not"], "part_b": ["want"] }],
    });
    let item = kwt(&short, Level::C1Advanced);
    for apostrophe in ["didn’t want", "didnʼt want"] {
        assert!(
            mark(&item, apostrophe, Level::C1Advanced).is_full(),
            "{apostrophe}"
        );
    }
}

#[test]
fn every_answer_and_split_point_is_tried() {
    let have = json!({
        "key_word": "HAVE", "gapped_sentence": "He ____ the meeting.",
        "answers": [
            { "part_a": ["may have"], "part_b": ["forgotten", "just forgotten"] },
            { "part_a": ["may just"], "part_b": ["have forgotten"] },
        ],
    });
    let item = kwt(&have, Level::C1Advanced);
    let marks = |answer| mark(&item, answer, Level::C1Advanced).awarded.to_string();
    assert_eq!(marks("may have forgotten"), "2");
    assert_eq!(marks("may just have forgotten"), "2");
    assert_eq!(marks("may just have forget"), "1");
    assert_eq!(marks("might have forgotten"), "1");
}

#[test]
fn two_answers_score_zero() {
    assert_eq!(
        awarded("a good idea to go / a nice idea to go").to_string(),
        "0"
    );
}

#[test]
fn the_points_scale_and_a_blank_half_accepts_nothing() {
    let four = kwt(&json!({ "points": 4 }), Level::C1Advanced);
    assert_eq!(
        mark(&four, "a good idea going", Level::C1Advanced),
        Mark::new(2.0, 4.0, Some(Note::Halves { right: 1 }))
    );
    let blanks = json!({
        "key_word": "IDEA", "gapped_sentence": "I ____.",
        "answers": [{ "part_a": ["it is", " "], "part_b": ["a good idea", ""] }],
    });
    let item = kwt(&blanks, Level::C1Advanced);
    let marks = |answer| mark(&item, answer, Level::C1Advanced).awarded.to_string();
    assert_eq!(marks("a good idea"), "1");
    assert_eq!(marks("it is a good idea"), "2");
}

#[test]
fn a_row_and_a_choice_are_all_or_nothing_and_writing_is_for_a_person() {
    let row: Item = serde_json::from_value(json!({
        "item_type": "mark_toggle", "prompt": "1 — 2", "correct": false
    }))
    .unwrap();
    assert!(mark(&row, "0", Level::Iq).is_full());
    assert!(!mark(&row, "1", Level::Iq).is_full());
    let matching: Item =
        serde_json::from_value(json!({ "item_type": "matching", "prompt": "p", "correct": "C" }))
            .unwrap();
    assert!(mark(&matching, "C", Level::A2Key).is_full());
    assert!(!mark(&matching, "A", Level::A2Key).is_full());
    let writing: Item = serde_json::from_value(json!({
        "item_type": "open_writing", "prompt": "p", "word_min": 25, "rubric": "r"
    }))
    .unwrap();
    assert_eq!(grade(&writing, "Dear Ann", Level::B1Preliminary), None);
}
