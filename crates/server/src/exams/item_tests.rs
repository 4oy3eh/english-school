//! Each item type read from a file and written back for the API: the
//! defaults of a missing field are filled in, nothing else changes. Then
//! the checks that refuse a broken item.

use serde_json::{Value, json};

use super::{Item, gap_markers};
use crate::exams::content::Level;

/// `file` read at `level`, checked against a pool of A and B, and written
/// back.
fn round_trip(file: &Value, level: Level) -> Result<Value, String> {
    let mut item: Item = serde_json::from_value(file.clone()).map_err(|error| error.to_string())?;
    item.for_level(level);
    item.check(&["A", "B"])?;
    serde_json::to_value(&item).map_err(|error| error.to_string())
}

/// What a file's item becomes in the API: the objective types.
fn objective_cases() -> Vec<(Value, Value)> {
    vec![
        (
            json!({ "item_type": "single_choice", "id": "q1", "prompt": "Which?", "correct": "B",
                    "options": [{ "kind": "text", "key": "A", "text": "a" },
                                { "kind": "image", "key": "B", "asset_id": "b.png" }] }),
            json!({ "item_type": "single_choice", "prompt": "Which?", "image": null, "correct": "B",
                    "options": [{ "kind": "text", "key": "A", "text": "a" },
                                { "kind": "image", "key": "B", "asset_id": "b.png", "alt": null }],
                    "shuffle_options": true, "points": 1 }),
        ),
        (
            json!({ "item_type": "gap_fill", "prompt": "It is ___.", "accepted": ["competition"],
                    "stem_word": "COMPETE", "max_words": 1, "numeric": false,
                    "partial": ["competing"], "partial_points": 1.0, "points": 2, "spelling": "exact" }),
            json!({ "item_type": "gap_fill", "prompt": "It is ___.", "image": null,
                    "accepted": ["competition"], "accepted_variants": [], "stem_word": "COMPETE",
                    "max_words": 1, "numeric": false, "partial": ["competing"],
                    "partial_points": 1.0, "points": 2 }),
        ),
        (
            json!({ "item_type": "matching", "prompt": "Who?", "correct": "A" }),
            json!({ "item_type": "matching", "prompt": "Who?", "correct": "A", "points": 1 }),
        ),
        (
            json!({ "item_type": "key_word_transformation", "prompt": "I think it is a good plan.",
                    "key_word": "IDEA", "gapped_sentence": "I think ____ plan.",
                    "answers": [{ "part_a": ["it is"], "part_b": ["a good idea"] }] }),
            json!({ "item_type": "key_word_transformation", "prompt": "I think it is a good plan.",
                    "key_word": "IDEA", "gapped_sentence": "I think ____ plan.",
                    "before_gap": "I think ", "after_gap": " plan.",
                    "answers": [{ "part_a": ["it is"], "part_b": ["a good idea"] }],
                    "min_words": 3, "max_words": 6, "points": 2 }),
        ),
    ]
}

/// What a file's item becomes in the API: the types a person marks and
/// the reasoning-test types.
fn marked_cases() -> Vec<(Value, Value)> {
    vec![
        (
            json!({ "item_type": "open_writing", "prompt": "Write an email.", "word_min": 100,
                    "rubric": "Covers all points.", "optional": true }),
            json!({ "item_type": "open_writing", "prompt": "Write an email.", "word_min": 100,
                    "bullet_points": [], "rubric": "Covers all points.", "grade_mode": "llm",
                    "optional": true, "points": 5 }),
        ),
        (
            json!({ "item_type": "colour_task", "prompt": "Colour the ball.", "asset_id": "park.png" }),
            json!({ "item_type": "colour_task", "prompt": "Colour the ball.", "asset_id": "park.png",
                    "palette": ["blue", "green", "red", "brown"], "key": "", "points": 5 }),
        ),
        (
            json!({ "item_type": "mark_toggle", "prompt": "3874 — 3847", "correct": true }),
            json!({ "item_type": "mark_toggle", "prompt": "3874 — 3847", "image": null, "correct": true }),
        ),
        (
            json!({ "item_type": "drawing", "prompt": "Divide the square.", "asset_id": "square.png",
                    "mode": "lines",
                    "target": { "mode": "lines", "square": { "x": 0.1, "y": 0.1, "w": 0.8, "h": 0.8 },
                                "segments": [{ "a": [0.0, 0.5], "b": [1.0, 0.5] }] } }),
            json!({ "item_type": "drawing", "prompt": "Divide the square.", "asset_id": "square.png",
                    "mode": "lines",
                    "target": { "mode": "lines", "square": { "x": 0.1, "y": 0.1, "w": 0.8, "h": 0.8 },
                                "segments": [{ "a": [0.0, 0.5], "b": [1.0, 0.5] }],
                                "tolerance": 0.08, "allow_transforms": true, "ignore_border": true },
                    "points": 1 }),
        ),
    ]
}

#[test]
fn every_item_type_reads_and_writes_back_with_its_defaults() -> Result<(), String> {
    for (file, api) in objective_cases().into_iter().chain(marked_cases()) {
        assert_eq!(round_trip(&file, Level::C1Advanced)?, api, "{file}");
    }
    Ok(())
}

#[test]
fn a_key_word_transformation_keeps_its_own_word_limits() -> Result<(), String> {
    let file = json!({ "item_type": "key_word_transformation", "prompt": "p", "key_word": "K",
                       "gapped_sentence": "a … b", "min_words": 2, "max_words": 4,
                       "answers": [{ "part_a": ["x"], "part_b": ["y"] }] });
    let api = round_trip(&file, Level::C2Proficiency)?;
    assert_eq!(
        (&api["min_words"], &api["max_words"]),
        (&json!(2), &json!(4))
    );
    assert_eq!(
        (&api["before_gap"], &api["after_gap"]),
        (&json!("a "), &json!(" b"))
    );
    Ok(())
}

#[test]
fn broken_items_are_refused() {
    let broken = [
        json!({ "item_type": "essay", "prompt": "Write." }),
        json!({ "item_type": "matching", "prompt": "Who?", "correct": "C" }),
        json!({ "item_type": "matching", "prompt": "Who?", "correct": "A", "points": 0 }),
        json!({ "item_type": "gap_fill", "prompt": "p", "accepted": ["x"],
                "partial": ["y"], "partial_points": 1.0 }),
        json!({ "item_type": "key_word_transformation", "prompt": "p", "key_word": "K",
                "gapped_sentence": "no gap here", "answers": [{ "part_a": ["x"], "part_b": ["y"] }] }),
        json!({ "item_type": "key_word_transformation", "prompt": "p", "key_word": "K",
                "gapped_sentence": "a ___ b", "answers": [{ "part_a": [], "part_b": ["y"] }] }),
        json!({ "item_type": "key_word_transformation", "prompt": "p", "key_word": "K",
                "gapped_sentence": "a ___ b", "answers": [{ "part_a": [" "], "part_b": ["y"] }] }),
        json!({ "item_type": "open_writing", "prompt": "p", "word_min": 0, "rubric": "r" }),
        json!({ "item_type": "colour_task", "prompt": "p", "asset_id": "a.png",
                "palette": ["red; background: url(x)"] }),
        json!({ "item_type": "drawing", "prompt": "p", "asset_id": "a.png", "mode": "region",
                "target": { "mode": "lines", "square": { "x": 0, "y": 0, "w": 1, "h": 1 },
                            "segments": [{ "a": [0, 0], "b": [1, 1] }] } }),
    ];
    for file in broken {
        assert!(round_trip(&file, Level::B2First).is_err(), "{file}");
    }
}

#[test]
fn gaps_are_runs_of_underscores_dots_or_an_ellipsis() {
    let spans = |sentence: &str| -> Vec<(usize, usize)> {
        gap_markers(sentence)
            .into_iter()
            .map(|gap| (gap.start, gap.end))
            .collect()
    };
    assert_eq!(spans("I ___ it."), [(2, 5)]);
    assert_eq!(spans("I .... it"), [(2, 6)]);
    assert_eq!(spans("I … it"), [(2, 5)]);
    assert_eq!(spans("A_B. Mr.. Smith"), []);
    assert_eq!(spans("___ and ___"), [(0, 3), (8, 11)]);
}

#[test]
fn answers_are_checked_unless_a_person_marks_them() -> Result<(), String> {
    let kwt: Item = serde_json::from_value(json!({
        "item_type": "key_word_transformation", "prompt": "p", "key_word": "IDEA",
        "gapped_sentence": "I ____.",
        "answers": [{ "part_a": ["it is", "it's"], "part_b": ["a good idea"] }]
    }))
    .map_err(|error| error.to_string())?;
    assert_eq!(kwt.check_answer("It's  a good idea"), Some(true));
    assert_eq!(kwt.check_answer("it is a good"), Some(false));
    let row: Item = serde_json::from_value(json!({
        "item_type": "mark_toggle", "prompt": "1 — 2", "correct": false
    }))
    .map_err(|error| error.to_string())?;
    assert_eq!(row.check_answer("0"), Some(true));
    assert_eq!(row.check_answer("1"), Some(false));
    let writing: Item = serde_json::from_value(json!({
        "item_type": "open_writing", "prompt": "p", "word_min": 25, "rubric": "r"
    }))
    .map_err(|error| error.to_string())?;
    assert_eq!(writing.check_answer("Dear Ann"), None);
    Ok(())
}

#[test]
fn a_blank_accepted_answer_accepts_nothing() -> Result<(), String> {
    let kwt: Item = serde_json::from_value(json!({
        "item_type": "key_word_transformation", "prompt": "p", "key_word": "IDEA",
        "gapped_sentence": "I ____.",
        "answers": [{ "part_a": ["it is", " "], "part_b": ["a good idea", ""] }]
    }))
    .map_err(|error| error.to_string())?;
    assert_eq!(kwt.check_answer("a good idea"), Some(false));
    assert_eq!(kwt.check_answer("it is"), Some(false));
    assert_eq!(kwt.check_answer("it is a good idea"), Some(true));
    let gap: Item = serde_json::from_value(json!({
        "item_type": "gap_fill", "prompt": "p", "accepted": ["cat", ""], "accepted_variants": [" "]
    }))
    .map_err(|error| error.to_string())?;
    assert_eq!(gap.check_answer(""), Some(false));
    assert_eq!(gap.check_answer("cat"), Some(true));
    Ok(())
}
