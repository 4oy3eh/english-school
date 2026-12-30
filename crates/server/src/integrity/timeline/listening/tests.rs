//! Tests of the Listening placement, the report and the Listening signs on
//! made-up attempts. One recording `talk.mp3` of 300 s plays under part 5
//! (items 51-56, three options each); question `n`'s answer is heard at
//! `30n` s and again at `150 + 20n` s, 3 s each. The play starts at
//! 1 000 000 ms.

use std::collections::{BTreeMap, HashMap};

use serde_json::json;

use super::{
    Clue, Group, Heard, Place, Save, TrackState, analyse, guess_chance, place_answer, plays,
    report::report,
};
use crate::integrity::{
    events::Kind,
    timeline::{
        Attempt, Data, Item, Mark, Placed,
        screening::{Extra, Tier, screen},
    },
};

/// When the recording's position is 0.
const START: i64 = 1_000_000;

/// The recording's length.
const LENGTH: i64 = 300_000;

/// The clues of question `number` (1-6).
fn heard(number: i16) -> Heard {
    let first = 30_000 * i64::from(number);
    let second = 150_000 + 20_000 * i64::from(number);
    Heard {
        recording: "talk.mp3".to_owned(),
        length: LENGTH,
        number,
        choices: 3,
        confidence: Some("high".to_owned()),
        clues: vec![
            Clue {
                hearing: 1,
                start: first,
                end: first + 3_000,
            },
            Clue {
                hearing: 2,
                start: second,
                end: second + 3_000,
            },
        ],
    }
}

/// An answer to `item` at `at` ms of the recording.
fn answer(at: i64, item: i64) -> Placed {
    Placed {
        at: START + at,
        kind: Kind::Answer,
        item_id: Some(item),
        chars: None,
        scripted: None,
        refused_text: None,
        detail: String::new(),
        stats: None,
        page: "p1".to_owned(),
        section_id: None,
        paras: None,
        translated_to: None,
        detected_by: None,
    }
}

/// The attempt with `answers` (ms of the recording, item), `right` items
/// right, its player ended unless `never_played`.
fn attempt(answers: &[(i64, i64)], right: &[i64], never_played: bool) -> Attempt {
    let items: Vec<i64> = (51..=56).collect();
    let marks = (items.iter())
        .map(|item| {
            let awarded = if right.contains(item) { 1.0 } else { 0.0 };
            let mark = Mark {
                awarded: Some(awarded),
                max: 1.0,
                by_key: Some(awarded),
            };
            (*item, mark)
        })
        .collect();
    let mut events: Vec<Placed> = answers
        .iter()
        .map(|(at, item)| answer(*at, *item))
        .collect();
    events.sort_by_key(|event| event.at);
    let state = TrackState {
        phase: "ended".to_owned(),
        position: LENGTH,
        plays: 1,
        changed_at: START + LENGTH,
    };
    Attempt {
        test_id: 7,
        items,
        events,
        marks,
        tracks: if never_played {
            HashMap::new()
        } else {
            HashMap::from([("talk.mp3".to_owned(), state)])
        },
        ..Attempt::default()
    }
}

/// The data of attempt 1 alone.
fn data(own: Attempt) -> Data {
    let items = (51..=56)
        .map(|item: i64| {
            let content = json!({ "prompt": format!("Question {item}") });
            let found = Item {
                section_id: 5,
                position: i32::try_from(item - 51).unwrap_or_default(),
                title: "Listening Part 1".to_owned(),
                skill: "listening".to_owned(),
                key: content.to_string(),
                content,
            };
            (item, found)
        })
        .collect();
    Data {
        attempt: 1,
        items,
        titles: HashMap::from([(5, "Listening Part 1".to_owned())]),
        attempts: BTreeMap::from([(1, own)]),
        recordings: HashMap::from([(5, "talk.mp3".to_owned())]),
        heard: (1..=6)
            .map(|number| (50 + i64::from(number), heard(number)))
            .collect(),
        ..Data::default()
    }
}

/// The Listening flags of `data`: code and tier.
fn flags(data: &Data) -> Vec<(&'static str, Tier)> {
    let codes = ["before_clue", "far_right", "never_played", "changed_after"];
    (screen(data, &Extra::default()).into_iter())
        .filter(|flag| codes.contains(&flag.code))
        .map(|flag| (flag.code, flag.tier))
        .collect()
}

/// Every question answered 10 s after its first clue's start, right.
fn honest() -> Vec<(i64, i64)> {
    (1..=6).map(|n| (30_000 * n + 10_000, 50 + n)).collect()
}

#[test]
fn an_answer_falls_before_in_time_with_or_far_from_its_clues() {
    let question = heard(2);
    assert_eq!(place_answer(50_000, &question).0, Place::Before);
    assert_eq!(
        place_answer(60_000, &question),
        (Place::InTime, "h1 +0 s".to_owned())
    );
    // 30 s after the clue's end still counts with it; a second later not.
    assert_eq!(place_answer(93_000, &question).0, Place::InTime);
    let far = place_answer(94_000, &question);
    assert_eq!(far, (Place::Far, "31 s after h1's clue".to_owned()));
    let after = place_answer(LENGTH + 5_000, &question).1;
    assert!(after.ends_with("5 s after the recording ended"), "{after}");
}

#[test]
fn a_part_without_a_recording_continues_the_play_before_it() {
    let mut found = data(attempt(&honest(), &[], false));
    let item = |section: i64, position: i32| Item {
        section_id: section,
        position,
        title: format!("Listening Part {section}"),
        skill: "listening".to_owned(),
        key: String::new(),
        content: json!({}),
    };
    found.items.insert(61, item(6, 0));
    found.items.insert(71, item(7, 0));
    found.recordings.insert(7, "other.mp3".to_owned());
    if let Some(own) = found.attempts.get_mut(&1) {
        own.items.extend([61, 71]);
    }
    let shape: Vec<(String, Vec<i64>)> = (plays(&found, 1).into_iter())
        .map(|play| (play.recording, play.sections))
        .collect();
    assert_eq!(
        shape,
        [
            ("talk.mp3".to_owned(), vec![5, 6]),
            ("other.mp3".to_owned(), vec![7])
        ]
    );
}

#[test]
fn honest_answers_in_time_trip_no_sign() {
    let found = data(attempt(&honest(), &[51, 52, 53, 54, 55, 56], false));
    let analysis = analyse(&found, 1);
    assert_eq!(analysis.answered.len(), 6);
    assert!(
        analysis
            .answered
            .iter()
            .all(|one| one.group() == Group::During)
    );
    let listening = report(&found, None);
    assert_eq!(
        listening.summary,
        "during 6, right after 0, late 0, far after 0 (before 0)"
    );
    assert!(listening.batches.is_empty());
    assert_eq!(flags(&found), []);
}

#[test]
fn right_answers_before_their_clue_beyond_guessing_annul() {
    // Five right of five before their clue, three options: 0.4 %.
    let early: Vec<(i64, i64)> = (1..=5).map(|n| (1_000 * n, 50 + n)).collect();
    let found = data(attempt(&early, &[51, 52, 53, 54, 55], false));
    assert_eq!(flags(&found), [("before_clue", Tier::Annul)]);
    // Four of four is 1.2 % by guessing: not a sign.
    let few = data(attempt(&early[..4], &[51, 52, 53, 54], false));
    assert_eq!(flags(&few), []);
}

#[test]
fn many_right_answers_long_after_the_recording_annul() {
    let late: Vec<(i64, i64)> = (1..=4)
        .map(|n| (LENGTH + 130_000 + 5_000 * n, 50 + n))
        .collect();
    let found = data(attempt(&late, &[51, 52, 53, 54], false));
    assert_eq!(flags(&found), [("far_right", Tier::Annul)]);
    let listening = report(&found, None);
    assert_eq!(
        listening.summary,
        "during 0, right after 0, late 0, far after 4 (before 0)"
    );
    let batch = listening.batches.first().map(|batch| batch.in_order);
    assert_eq!(batch, Some(true));
}

#[test]
fn answers_under_a_recording_never_started_annul() {
    let found = data(attempt(&honest(), &[51, 52, 53], true));
    assert_eq!(flags(&found), [("never_played", Tier::Annul)]);
}

#[test]
fn the_report_lists_and_counts_answers_under_a_recording_never_started() {
    let found = report(&data(attempt(&honest(), &[51, 52, 53], true)), None);
    let recording = &found.recordings[0];
    assert!(recording.questions.is_empty(), "no start: nothing placed");
    assert_eq!(
        recording.answered_no_start,
        [
            "L1 right", "L2 right", "L3 right", "L4 wrong", "L5 wrong", "L6 wrong"
        ]
    );
    assert!(
        found
            .all
            .contains("; no start 6 (right 3; 3 of 6 choices right: ")
    );
    assert_eq!(
        found.parts.len(),
        1,
        "the part is counted though nothing is placed"
    );
    assert!(found.parts[0].starts_with("Listening Part 1: before 0"));
    assert!(found.summary.ends_with(", no start 6"));
    let played = report(&data(attempt(&honest(), &[51], false)), None);
    assert_eq!(played.recordings[0].answered_no_start, Vec::<String>::new());
    assert!(!played.all.contains("no start") && !played.summary.contains("no start"));
}

#[test]
fn a_right_answer_replacing_another_after_the_end_is_a_suspicion() {
    let mut answers = honest();
    answers.push((LENGTH + 10_000, 51));
    let mut own = attempt(&answers, &[51, 52, 53, 54, 55, 56], false);
    own.saves.insert(
        51,
        vec![
            Save {
                at: START + 40_000,
                text: "A".to_owned(),
            },
            Save {
                at: START + LENGTH + 10_000,
                text: "B".to_owned(),
            },
        ],
    );
    let found = data(own);
    assert_eq!(flags(&found), [("changed_after", Tier::Suspicion)]);
    let changed = (analyse(&found, 1).answered.iter())
        .find(|one| one.item == 51)
        .and_then(|one| one.changed);
    assert_eq!(changed, Some("replaced after the recording ended"));
}

#[test]
fn the_chance_of_guessing_is_the_poisson_binomial_tail() {
    // R19's example: 6 of 8 with three options, about 2 %.
    let chance = guess_chance(&[1.0 / 3.0; 8], 6);
    assert!((chance - 0.0197).abs() < 0.0005, "{chance}");
    assert!((guess_chance(&[0.5, 0.5], 0) - 1.0).abs() < 1e-9);
}
