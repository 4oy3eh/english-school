//! The made-up exam of the exam and lesson tests, written at run time: the
//! Cambridge papers are never committed to the public repository.

use std::path::PathBuf;

use serde_json::{Value, json};
use server::{db, exams::import_exam};

use crate::common::App;

/// Bytes of the made-up recording; any content will do.
pub const RECORDING: &[u8] = b"not really an mp3, but served like one";

/// A small exam with every stimulus kind the old papers use most, and one
/// item type the platform does not show yet.
pub fn exam_file() -> Value {
    json!({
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
                          "word_min": 25, "rubric": "…" }] }
        ]
    })
}

/// Writes `exam` and its files into a folder of the app; returns the JSON
/// file. `with_recording` false leaves `talk.mp3` out.
pub fn write_exam(app: &App, exam: &Value, with_recording: bool) -> Result<PathBuf, db::Error> {
    let dir = app.assets_dir.join("source");
    std::fs::create_dir_all(dir.join("assets"))?;
    std::fs::write(dir.join("assets").join("sign.png"), b"a sign")?;
    if with_recording {
        std::fs::write(dir.join("assets").join("talk.mp3"), RECORDING)?;
    }
    let file = dir.join("exam.json");
    std::fs::write(&file, exam.to_string())?;
    Ok(file)
}

/// Imports the made-up exam; returns its id.
pub async fn import(app: &App) -> Result<i64, db::Error> {
    let file = write_exam(app, &exam_file(), true)?;
    let imported = import_exam(app.database.pool(), &file, &app.assets_dir).await?;
    assert_eq!(
        (imported.sections, imported.items, imported.assets),
        (4, 4, 2)
    );
    Ok(imported.id)
}
