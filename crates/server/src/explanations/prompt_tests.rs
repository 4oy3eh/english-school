//! Tests of what the AI is shown of an item, which items it explains, the
//! prompt and the check of a result.

use serde_json::{Value, json};

use super::prompt::{Basis, Length, Texts, basis, check, prompt, shown_language};
use crate::{
    ai::settings::FeedbackLanguage,
    exams::{
        content::{Level, Skill, Stimulus},
        item::Item,
    },
};

/// The item read from `value`.
fn item(value: Value) -> Item {
    serde_json::from_value(value).unwrap_or_else(|error| panic!("an item: {error}"))
}

/// The stimulus read from `value`.
fn stimulus(value: Value) -> Stimulus {
    serde_json::from_value(value).unwrap_or_else(|error| panic!("a stimulus: {error}"))
}

/// A passage without pictures.
fn passage() -> Stimulus {
    stimulus(json!({ "kind": "passage_text", "text": "Ann walks to school." }))
}

/// A choice of two text options; "B" is right.
fn choice() -> Item {
    item(
        json!({ "item_type": "single_choice", "prompt": "How does Ann go to school?",
                 "options": [{ "kind": "text", "key": "A", "text": "by bus" },
                             { "kind": "text", "key": "B", "text": "on foot" }],
                 "correct": "B" }),
    )
}

#[test]
fn a_reading_choice_shows_its_text_question_and_key() {
    let shown = basis(Level::B1Preliminary, Skill::Reading, &passage(), &choice());
    assert_eq!(
        shown,
        Some(Basis {
            level: Level::B1Preliminary,
            item_type: "single_choice".to_owned(),
            stimulus: "Ann walks to school.".to_owned(),
            question: "How does Ann go to school? [by bus; on foot]".to_owned(),
            key: "on foot".to_owned(),
        })
    );
}

#[test]
fn listening_pictures_writing_and_the_reasoning_test_are_not_explained() {
    let level = Level::B1Preliminary;
    assert_eq!(basis(level, Skill::Listening, &passage(), &choice()), None);
    assert_eq!(
        basis(Level::Iq, Skill::Reading, &passage(), &choice()),
        None
    );
    let pictured =
        stimulus(json!({ "kind": "passage_text", "text": "A sign.", "images": ["a.png"] }));
    assert_eq!(basis(level, Skill::Reading, &pictured, &choice()), None);
    let signs = stimulus(json!({ "kind": "image_set", "asset_ids": ["a.png"] }));
    assert_eq!(basis(level, Skill::Reading, &signs, &choice()), None);
    let with_picture = item(json!({ "item_type": "gap_fill", "prompt": "It is ___.",
                                     "image": "a.png", "accepted": ["red"] }));
    assert_eq!(
        basis(level, Skill::Reading, &passage(), &with_picture),
        None
    );
    let writing = item(
        json!({ "item_type": "open_writing", "prompt": "Write.", "word_min": 25,
                               "rubric": "Any." }),
    );
    assert_eq!(basis(level, Skill::Writing, &passage(), &writing), None);
}

#[test]
fn a_pool_lists_its_options_and_a_word_formation_its_stem() {
    let pool = stimulus(json!({ "kind": "matching_pool", "text": "Three friends.",
                                "options": [{ "key": "A", "text": "Ann" }, { "key": "B", "text": "Ben" }] }));
    let matching =
        item(json!({ "item_type": "matching", "prompt": "Who likes tea?", "correct": "B" }));
    let shown = basis(Level::A2Key, Skill::Reading, &pool, &matching);
    assert_eq!(
        shown.map(|shown| (shown.stimulus, shown.key)),
        Some(("Three friends.\nA: Ann\nB: Ben".to_owned(), "B".to_owned()))
    );
    let formation = item(
        json!({ "item_type": "gap_fill", "prompt": "There is a lot of ___.",
                                 "stem_word": "COMPETE", "accepted": ["competition"] }),
    );
    let shown = basis(Level::B2First, Skill::Reading, &passage(), &formation);
    assert_eq!(
        shown.map(|shown| shown.question),
        Some("There is a lot of ___. (a word made from COMPETE)".to_owned())
    );
}

#[test]
fn texts_are_shown_in_english_from_b2_up() {
    let school = FeedbackLanguage::Uk;
    assert_eq!(shown_language(Level::B1Preliminary, school), school);
    assert_eq!(shown_language(Level::A2Flyers, school), school);
    for level in [Level::B2First, Level::C1Advanced, Level::C2Proficiency] {
        assert_eq!(shown_language(level, school), FeedbackLanguage::En);
    }
}

#[test]
fn the_prompt_fences_the_item_and_asks_for_its_length_in_three_languages() {
    let shown = basis(Level::B1Preliminary, Skill::Reading, &passage(), &choice());
    let shown = shown.unwrap_or_else(|| panic!("explained"));
    let text = prompt(
        &shown,
        "Reading Part 1, question 2",
        Length::Short,
        "abc123",
    );
    assert!(text.contains("<<<ITEM_abc123>>>\nReading Part 1, question 2\nTEXT:\nAnn walks"));
    assert!(
        text.contains("KEY: on foot\n<<<END_ITEM_abc123>>>"),
        "{text}"
    );
    assert!(text.contains("never by a letter or its place"));
    assert!(text.contains("At most 40 words in each language"));
    assert!(text.contains(r#"{"en": "...", "uk": "...", "ru": "..."}"#));
    let full = prompt(&shown, "Reading Part 1, question 2", Length::Full, "abc123");
    assert!(full.contains("At most 100 words in each language"));
}

#[test]
fn a_result_has_three_texts_within_half_again_its_length() {
    let ok = json!({ "en": " Ann walks. ", "uk": "Енн іде пішки.", "ru": "Энн идёт пешком." });
    assert_eq!(
        check(Length::Short, &ok),
        Ok(Texts {
            en: "Ann walks.".to_owned(),
            uk: "Енн іде пішки.".to_owned(),
            ru: "Энн идёт пешком.".to_owned(),
        })
    );
    let long = vec!["word"; 61].join(" ");
    let refused = check(
        Length::Short,
        &json!({ "en": long, "uk": "так", "ru": "да" }),
    );
    assert_eq!(refused, Err("\"en\" has 61 words; at most 60".to_owned()));
    assert!(
        check(
            Length::Full,
            &json!({ "en": long, "uk": "так", "ru": "да" })
        )
        .is_ok()
    );
    let empty = check(
        Length::Full,
        &json!({ "en": "Yes.", "uk": " ", "ru": "Да." }),
    );
    assert_eq!(
        empty,
        Err("\"uk\" must have 1 to 2000 characters".to_owned())
    );
    assert!(check(Length::Full, &json!({ "en": "Yes." })).is_err());
}
