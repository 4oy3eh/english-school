//! The old version's gap-fill tests (`test_grading.py`,
//! `test_grading_numbers.py`, `test_levels_b2_c2.py`,
//! `test_open_answers_raw_norms.py`), minus the accepted typos: spelling
//! must be right everywhere now.

use serde_json::{Value, json};

use super::super::{Mark, Note, grade};
use crate::exams::{content::Level, item::Item};

/// A gap with `accepted` and the other fields of `more`.
fn gap(accepted: &[&str], more: &Value) -> Item {
    let mut fields = json!({ "item_type": "gap_fill", "prompt": "p", "accepted": accepted });
    if let (Some(fields), Some(more)) = (fields.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    serde_json::from_value(fields).unwrap()
}

/// The marks of `answer` to `item` at A2 Key.
fn mark(item: &Item, answer: &str) -> Mark {
    grade(item, answer, Level::A2Key).unwrap()
}

/// Whether `answer` earns marks.
fn scores(item: &Item, answer: &str) -> bool {
    mark(item, answer).awarded > 0.0
}

#[test]
fn case_spaces_and_typography_never_decide() {
    let item = gap(&["house"], &json!({ "accepted_variants": ["haus"] }));
    assert!(scores(&item, "  House "));
    assert!(scores(&item, "HAUS"));
    let clock = gap(&["o’clock"], &json!({ "rejected": ["don’t"] }));
    assert!(scores(&clock, "o'clock"));
    assert!(scores(&clock, "oʼclock"));
    assert!(!scores(&clock, "don't"));
}

#[test]
fn a_misspelling_is_wrong_in_every_skill_and_level() {
    let item = gap(&["festival"], &json!({}));
    for level in [Level::A2Key, Level::B2First, Level::C2Proficiency] {
        assert!(
            !grade(&item, "festivel", level).unwrap().is_full(),
            "{level:?}"
        );
    }
    assert!(!scores(&gap(&["twelve"], &json!({})), "twelv"));
}

#[test]
fn a_blank_scores_zero() {
    let item = gap(&["cat", ""], &json!({ "accepted_variants": [" "] }));
    for blank in ["", "   "] {
        assert_eq!(mark(&item, blank), Mark::new(0.0, 1.0, None));
    }
    assert!(scores(&item, "cat"));
}

#[test]
fn digits_and_words_are_one_answer() {
    let pairs = [
        ("12", "twelve"),
        ("twelve", "12"),
        ("20", "twenty"),
        ("21", "twenty-one"),
        ("21", "twenty one"),
        ("21", "Twenty-One"),
        ("twenty-one", "twenty one"),
        ("100", "a hundred"),
        ("100", "one hundred"),
        ("105", "one hundred and five"),
        ("one hundred and five", "105"),
        ("0", "zero"),
        ("3rd", "third"),
        ("third", "3rd"),
        ("21st", "twenty-first"),
        ("12 apples", "twelve apples"),
        ("twelve apples", "12 apples"),
    ];
    for (key, answer) in pairs {
        assert!(scores(&gap(&[key], &json!({})), answer), "{key} / {answer}");
    }
    let variant = gap(
        &["august"],
        &json!({ "accepted_variants": ["20th of August"] }),
    );
    assert!(scores(&variant, "twentieth of august"));
}

#[test]
fn a_different_number_never_matches() {
    let pairs = [
        ("seven", "eleven"),
        ("7", "eleven"),
        ("11", "seven"),
        ("13", "30"),
        ("13", "thirty"),
        ("thirteen", "30"),
        ("15", "fifty"),
        ("fifty", "15"),
        ("19", "ninety"),
        ("19", "nine"),
        ("21", "twenty"),
        ("21", "twenty-two"),
        ("21", "twenty first"),
        ("3rd", "three"),
        ("third", "3"),
        ("12", "twelfth"),
        ("12", "120"),
        ("105", "one hundred fifty"),
        ("12 apples", "eleven apples"),
        ("12", "twelve apples"),
        ("12", "1 2"),
        ("65", "fifty-six"),
    ];
    for (key, answer) in pairs {
        assert!(
            !scores(&gap(&[key], &json!({})), answer),
            "{key} / {answer}"
        );
    }
}

#[test]
fn a_rejected_form_or_value_wins() {
    let digits_only = gap(&["12"], &json!({ "rejected": ["twelve"] }));
    assert!(scores(&digits_only, "12"));
    assert!(!scores(&digits_only, "Twelve "));
    let words_only = gap(&["twelve"], &json!({ "rejected": ["12"] }));
    assert!(scores(&words_only, "twelve"));
    assert!(!scores(&words_only, "12"));
    let no_words = gap(&["21"], &json!({ "rejected": ["twenty one"] }));
    assert!(scores(&no_words, "21"));
    assert!(!scores(&no_words, "twenty-one"));
}

#[test]
fn a_word_limit_refuses_two_answers_and_extra_words() {
    let item = gap(&["which", "that"], &json!({ "max_words": 1 }));
    assert!(scores(&item, "which"));
    assert!(scores(&item, "Which."));
    assert_eq!(mark(&item, "which/that").note, Some(Note::TwoAnswers));
    let extra = Note::TooManyWords { count: 2, most: 1 };
    assert_eq!(mark(&item, "which that").note, Some(extra));
    assert!(!scores(&gap(&["which", "that"], &json!({})), "which that"));
}

#[test]
fn a_contraction_is_two_words_but_cant_is_one_at_b2() {
    let not = gap(&["not"], &json!({ "max_words": 1 }));
    assert!(!grade(&not, "isn't", Level::B2First).unwrap().is_full());
    let cant = gap(&["can't", "cannot"], &json!({ "max_words": 1 }));
    assert!(grade(&cant, "can't", Level::B2First).unwrap().is_full());
}

#[test]
fn an_answer_in_the_key_always_passes_the_word_limit() {
    for answer in ["7.30", "2,000", "3.5", "21/06"] {
        assert!(
            scores(&gap(&[answer], &json!({ "max_words": 1 })), answer),
            "{answer}"
        );
    }
    assert!(!scores(
        &gap(&["21/06"], &json!({ "max_words": 1 })),
        "21/07"
    ));
}

/// The old version's Russian open question: two marks and a partial
/// answer. Its `review_unmatched` flag, still in stored exams, is not read:
/// an answer not in the key is wrong (owner, 2026-12-22).
fn open_question() -> Item {
    gap(
        &["пушистые зверьки"],
        &json!({ "partial": ["звери"], "points": 2, "review_unmatched": true }),
    )
}

#[test]
fn an_open_answer_is_full_partial_or_wrong() {
    let item = open_question();
    for full in [
        "пушистые зверьки",
        "  Пушистые Зверьки. ",
        "«пушистые зверьки»",
    ] {
        assert_eq!(mark(&item, full), Mark::new(2.0, 2.0, None), "{full}");
    }
    for part in ["звери", "Звери!"] {
        assert_eq!(mark(&item, part), Mark::new(1.0, 2.0, Some(Note::Partial)));
    }
    for wrong in ["коты", "«пушистый зверёк»", "пушистые зверки", " "]
    {
        assert_eq!(mark(&item, wrong), Mark::new(0.0, 2.0, None), "{wrong}");
    }
}

#[test]
fn punctuation_around_any_answer_never_decides() {
    let item = gap(&["Mr. Brown"], &json!({}));
    assert!(scores(&item, "mr. brown!"));
    assert!(scores(&item, "(Mr. Brown)"));
    assert!(!scores(&item, "Mr Brown"));
}

#[test]
fn yo_is_ye_both_ways() {
    let item = gap(&["ёлки"], &json!({}));
    assert!(scores(&item, "елки"));
    assert!(scores(&item, "ЁЛКИ"));
}

#[test]
fn partial_marks_and_rejected_forms_of_an_open_answer() {
    let three = gap(
        &["пушистые зверьки"],
        &json!({ "partial": ["звери"], "points": 3, "partial_points": 2.0 }),
    );
    assert_eq!(mark(&three, "звери").awarded.to_string(), "2");
    assert_eq!(mark(&three, "пушистые зверьки").awarded.to_string(), "3");
    let rejected = gap(&["пушистые зверьки"], &json!({ "rejected": ["зверьки"] }));
    assert_eq!(mark(&rejected, "зверьки"), Mark::new(0.0, 1.0, None));
    let plain = gap(&["пушистые зверьки"], &json!({ "partial": ["звери"] }));
    assert_eq!(mark(&plain, "коты"), Mark::new(0.0, 1.0, None));
    assert!(scores(&plain, "звери"));
}
