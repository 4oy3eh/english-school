//! The made-up exam of the exam and lesson tests, written at run time: the
//! Cambridge papers are never committed to the public repository.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use server::{db, exams::import_exam};

use crate::common::App;

/// Bytes of the made-up recording; any content will do.
pub const RECORDING: &[u8] = b"not really an mp3, but served like one";

/// A small exam with every stimulus kind and every item type. The first
/// four sections are what the lesson tests walk through; the rest show the
/// other item types and fields.
pub fn exam_file() -> Value {
    let mut exam = json!({
        "id": "made-up-a2", "title": "Made-up A2 test", "level": "A2_KEY", "status": "draft",
        "sections": [
            { "id": "s1", "title": "Reading Part 1", "skill": "reading",
              "stimulus": { "kind": "image_set", "asset_ids": ["sign.png"] },
              "items": [{ "item_type": "single_choice", "id": "q1", "prompt": "What does the sign say?",
                          "options": [{ "kind": "text", "key": "A", "text": "Open" },
                                      { "kind": "text", "key": "B", "text": "Closed" }],
                          "correct": "B", "shuffle_options": false }] },
            { "id": "s2", "title": "Reading Part 2", "skill": "reading",
              "stimulus": { "kind": "matching_pool", "text": "Three friends.",
                            "options": [{ "key": "A", "text": "Ann" }, { "key": "B", "text": "Ben" }] },
              "items": [{ "item_type": "matching", "id": "q2", "prompt": "Who likes tea?", "correct": "B" }] },
            { "id": "s3", "title": "Listening Part 1", "skill": "listening",
              "stimulus": { "kind": "audio_asset", "asset_id": "talk.mp3", "plays": 1, "locked": true },
              "items": [{ "item_type": "gap_fill", "id": "q3", "prompt": "The shop opens on ___.",
                          "accepted": ["Tuesday"], "accepted_variants": ["Tuesday"] }] },
            { "id": "s4", "title": "Writing Part 1", "skill": "writing",
              "stimulus": { "kind": "passage_text", "text": "Write to a friend." },
              "items": [{ "item_type": "open_writing", "id": "q4", "prompt": "Write 25 words.",
                          "word_min": 25, "rubric": "Mentions the day.",
                          "bullet_points": ["say when", "say where"], "optional": true }] }
        ]
    });
    if let Some(sections) = exam["sections"].as_array_mut() {
        sections.extend(other_sections());
    }
    exam
}

/// The sections after the lesson tests' four: Use of English, a listening
/// pool with its own recording, colouring and the reasoning-test types.
fn other_sections() -> Vec<Value> {
    let sections = json!([
        { "id": "s5", "title": "Reading Part 5", "skill": "reading",
          "reported_skill": "use_of_english",
          "stimulus": { "kind": "passage_text", "text": "Finish the sentences." },
          "items": [{ "item_type": "key_word_transformation", "id": "q5",
                      "prompt": "I think it is a good plan.", "key_word": "IDEA",
                      "gapped_sentence": "I think ____ plan.",
                      "answers": [{ "part_a": ["it is", "it's"], "part_b": ["a good idea"] }] },
                    { "item_type": "gap_fill", "id": "q6", "prompt": "There is a lot of ___.",
                      "stem_word": "COMPETE", "max_words": 1, "accepted": ["competition"],
                      "partial": ["competing"], "points": 2 }] },
        { "id": "s6", "title": "Listening Part 4", "skill": "listening",
          "stimulus": { "kind": "matching_pool", "each_option_once": true,
                        "audio": { "kind": "audio_asset", "asset_id": "part4.mp3" },
                        "options": [{ "key": "A", "text": "a sign", "image": "sign.png" },
                                    { "key": "B", "text": "a song" },
                                    { "key": "C", "text": "a shop" }] },
          "items": [{ "item_type": "matching", "id": "q7", "prompt": "Ann talks about", "correct": "A" },
                    { "item_type": "matching", "id": "q8", "prompt": "Ben talks about", "correct": "C" }] },
        { "id": "s7", "title": "Listening Part 5", "skill": "listening",
          "stimulus": { "kind": "passage_text", "text": "Listen and colour." },
          "items": [{ "item_type": "colour_task", "id": "q9", "prompt": "Colour the ball.",
                      "asset_id": "scene.png", "key": "The ball is red." }] },
        { "id": "s8", "title": "Reasoning", "skill": "reading",
          "stimulus": { "kind": "passage_text", "text": "Mark every pair that differs." },
          "items": [{ "item_type": "mark_toggle", "id": "q10", "prompt": "3874 — 3847", "correct": true },
                    { "item_type": "mark_toggle", "id": "q11", "prompt": "5120 — 5120", "correct": false },
                    { "item_type": "drawing", "id": "q12", "prompt": "Draw what is missing.",
                      "asset_id": "scene.png", "mode": "region",
                      "target": { "mode": "region",
                                  "zones": [{ "kind": "rect", "x": 0.25, "y": 0.25, "w": 0.5, "h": 0.5 }] } }] }
    ]);
    match sections {
        Value::Array(sections) => sections,
        _ => Vec::new(),
    }
}

/// Writes `exam` and its files into a folder of the app; returns the JSON
/// file. `with_recording` false leaves `talk.mp3` out.
pub fn write_exam(app: &App, exam: &Value, with_recording: bool) -> Result<PathBuf, db::Error> {
    let dir = app.assets_dir.join("source");
    std::fs::create_dir_all(dir.join("assets"))?;
    std::fs::write(dir.join("assets").join("sign.png"), b"a sign")?;
    std::fs::write(dir.join("assets").join("scene.png"), b"a scene")?;
    std::fs::write(dir.join("assets").join("part4.mp3"), RECORDING)?;
    if with_recording {
        std::fs::write(dir.join("assets").join("talk.mp3"), RECORDING)?;
    }
    let file = dir.join("exam.json");
    std::fs::write(&file, exam.to_string())?;
    Ok(file)
}

/// Writes a made-up clue file into the exam folder `folder`'s
/// `assets-src`: question `q3` of `talk.mp3` (60 s) heard at 5-12 s and at
/// 40-42 s.
#[allow(
    dead_code,
    reason = "only the tests of the Listening clues write a clue file"
)]
pub fn write_clues(folder: &Path, question: &str) -> Result<(), db::Error> {
    let clues = json!({
        "note": "made up for the tests",
        "files": { "talk.mp3": { "duration": 60.0 } },
        "questions": [{ "item_id": question, "number": 1, "file": "talk.mp3", "choices": 0,
                        "confidence": "high",
                        "clues": [{ "hearing": 1, "start": 5.0, "end": 12.0 },
                                  { "hearing": 2, "start": 40.0, "end": 42.0 }] }],
    });
    let dir = folder.join("assets-src");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("listening-clues.json"), clues.to_string())?;
    Ok(())
}

/// Imports the made-up exam; returns its id.
pub async fn import(app: &App) -> Result<i64, db::Error> {
    let file = write_exam(app, &exam_file(), true)?;
    let imported = import_exam(app.database.pool(), &file, &app.assets_dir).await?;
    assert_eq!(
        (imported.sections, imported.items, imported.assets),
        (8, 12, 4)
    );
    Ok(imported.id)
}
