//! Tests of the behaviour timeline on made-up attempts: the numbers of
//! `review.py`'s reports, computed on hand-built events.
//!
//! The attempt reviewed (1) and a peer of its test (2) sat `Reading Part 1`
//! (section 1, three separate questions), `Reading Part 5` (section 2, a
//! text of 120 words, two questions) and `Writing Part 1` (section 3). A
//! peer of another test (3) sat the same `Reading Part 1` under other ids
//! (section 101). Times are milliseconds from 0.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use super::{
    Attempt, Data, Item, Mark, Placed, Share, away,
    clock::away_between,
    finished::{Finished, Reviewed, finished, unreviewed},
    pace, parts, returns,
    text::{first_words, paragraphs, part_title, words},
    translated, window,
};
use crate::integrity::events::Kind;

/// An item's content: `prompt` with two options of one word.
fn content(prompt: &str) -> Value {
    json!({ "id": "q", "prompt": prompt,
            "options": [{ "key": "A", "text": "yes" }, { "key": "B", "text": "no" }] })
}

/// An item of `section` at `position`.
fn item(section: i64, position: i32, title: &str, skill: &str, content: Value) -> Item {
    let mut keyed = content.clone();
    if let Some(fields) = keyed.as_object_mut() {
        fields.remove("id");
    }
    Item {
        section_id: section,
        position,
        title: title.to_owned(),
        skill: skill.to_owned(),
        key: keyed.to_string(),
        content,
    }
}

/// An event of `kind` at `at` on page `p1`.
pub(super) fn event(at: i64, kind: Kind) -> Placed {
    Placed {
        at,
        kind,
        item_id: None,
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

/// An answer to `item` at `at`.
pub(super) fn answer(at: i64, item: i64) -> Placed {
    Placed {
        item_id: Some(item),
        ..event(at, Kind::Answer)
    }
}

/// A move to part `section` at `at`.
pub(super) fn shown(at: i64, section: i64) -> Placed {
    Placed {
        section_id: Some(section),
        ..event(at, Kind::Part)
    }
}

/// A switch away from `from` to `to`: blur, hidden, visible, focus.
fn switch(from: i64, to: i64) -> [Placed; 4] {
    [
        event(from, Kind::Blur),
        event(from + 1, Kind::Hidden),
        event(to - 1, Kind::Visible),
        event(to, Kind::Focus),
    ]
}

/// Marks: full for `right`, none for the rest of `items`.
fn marks(items: &[i64], right: &[i64]) -> HashMap<i64, Mark> {
    (items.iter())
        .map(|item| {
            let awarded = if right.contains(item) { 1.0 } else { 0.0 };
            let mark = Mark {
                awarded: Some(awarded),
                max: 1.0,
                by_key: Some(awarded),
            };
            (*item, mark)
        })
        .collect()
}

/// The items of the three sections and of the other test's part.
fn items() -> HashMap<i64, Item> {
    let questions = [
        "Which sign says the shop is closed on Sunday afternoons",
        "Where can you leave your bike",
        "What does Ann want",
    ];
    let mut items = HashMap::new();
    for (position, prompt) in (0..).zip(questions) {
        let id = 11 + i64::from(position);
        items.insert(
            id,
            item(1, position, "Reading Part 1", "reading", content(prompt)),
        );
        let other = item(101, position, "Reading Part 1", "reading", content(prompt));
        items.insert(id + 100, other);
    }
    let why = item(2, 0, "Reading Part 5", "reading", content("Why did Tom go"));
    items.insert(21, why);
    let what = item(
        2,
        1,
        "Reading Part 5",
        "reading",
        content("What did he find"),
    );
    items.insert(22, what);
    let writing = json!({ "id": "w", "prompt": "Write 25 words.", "word_min": 25 });
    items.insert(31, item(3, 0, "Writing Part 1", "writing", writing));
    items
}

/// The attempt reviewed: two switches in Part 1, Part 5 read fast.
fn own() -> Attempt {
    let mut events = vec![event(0, Kind::PageLoad), shown(100, 1), answer(10_000, 11)];
    events.extend(switch(11_000, 21_000));
    events.push(answer(22_000, 12));
    events.extend(switch(23_000, 33_000));
    events.extend([
        answer(34_500, 13),
        shown(40_000, 2),
        answer(50_000, 21),
        answer(60_000, 22),
    ]);
    Attempt {
        test_id: 7,
        items: vec![11, 12, 13, 21, 22, 31],
        events,
        seen: HashMap::from([(1, 100), (2, 40_000)]),
        marks: marks(&[11, 12, 13, 21, 22], &[11, 12, 21, 22]),
        ..Attempt::default()
    }
}

/// The peer of the same test: quick on Part 1, slow on Part 5.
fn peer() -> Attempt {
    let events = vec![
        event(0, Kind::PageLoad),
        shown(100, 1),
        answer(5_000, 11),
        answer(6_000, 12),
        answer(7_000, 13),
        shown(10_000, 2),
        answer(60_000, 21),
        answer(70_000, 22),
    ];
    Attempt {
        test_id: 7,
        items: vec![11, 12, 13, 21, 22, 31],
        events,
        seen: HashMap::from([(1, 100), (2, 10_000)]),
        marks: marks(&[11, 12, 13, 21, 22], &[11, 12, 13, 21, 22]),
        ..Attempt::default()
    }
}

/// The peer of another test, with Part 1 under other ids.
fn other_test() -> Attempt {
    let events = vec![
        event(0, Kind::PageLoad),
        shown(100, 101),
        answer(5_000, 111),
        answer(7_000, 112),
        answer(9_000, 113),
    ];
    Attempt {
        test_id: 8,
        items: vec![111, 112, 113],
        events,
        seen: HashMap::from([(101, 100)]),
        marks: marks(&[111, 112, 113], &[111, 112, 113]),
        ..Attempt::default()
    }
}

/// The three attempts, attempt 1 reviewed.
pub(super) fn data() -> Data {
    let text = vec!["word"; 120].join(" ");
    Data {
        attempt: 1,
        items: items(),
        titles: HashMap::from([
            (1, "Reading Part 1".to_owned()),
            (2, "Reading Part 5".to_owned()),
            (3, "Writing Part 1".to_owned()),
            (101, "Reading Part 1".to_owned()),
        ]),
        texts: HashMap::from([(2, text), (3, "Write to a friend.".to_owned())]),
        attempts: BTreeMap::from([(1, own()), (2, peer()), (3, other_test())]),
        answers: HashMap::from([(11, "A".to_owned())]),
        ..Data::default()
    }
}

/// Whether two floats are equal to a hundredth.
fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 0.005
}

#[test]
fn words_join_apostrophes_and_hyphens() {
    assert_eq!(words("Tom's well-known café, 3 times — isn't it?"), 7);
    assert_eq!(words("- ' -"), 0);
}

#[test]
fn paragraphs_part_at_blank_lines_else_at_line_breaks() {
    assert_eq!(
        paragraphs("\n One\ntwo \n \n Three\n"),
        ["One\ntwo", "Three"]
    );
    assert_eq!(paragraphs("One\nTwo\r\nThree"), ["One", "Two", "Three"]);
    assert_eq!(paragraphs(" \n "), Vec::<&str>::new());
    assert_eq!(first_words("a b c d e f g"), "a b c d e f …");
}

#[test]
fn a_subtitle_is_cut_from_a_part_s_title() {
    assert_eq!(part_title("Reading Part 1 – Question 3"), "Reading Part 1");
    assert_eq!(part_title("Reading Part 1 - Q3"), "Reading Part 1");
    assert_eq!(part_title("Self-study"), "Self-study");
}

#[test]
fn time_away_counts_only_while_every_page_is_away() {
    let mut events = vec![event(0, Kind::PageLoad)];
    events.extend(switch(1_000, 5_000));
    assert_eq!(away_between(&events, 0, 10_000), 4_000);
    assert_eq!(away_between(&events, 2_000, 3_000), 1_000);
    // A second tab that is on screen keeps the student present.
    let other = Placed {
        page: "p2".to_owned(),
        ..event(1_500, Kind::Focus)
    };
    events.insert(3, other);
    assert_eq!(away_between(&events, 0, 10_000), 500);
}

#[test]
fn an_answer_right_after_a_return_is_too_fast_to_read() {
    let found = returns::report(&data(), None);
    assert_eq!(found.returns.len(), 2, "a hidden inside a blur counts once");
    let first = &found.returns[0];
    assert_eq!((first.item_id, first.words), (12, 8));
    assert!(near(first.away_s, 10.0) && near(first.answer_after_s, 1.0));
    assert!(near(first.before_s, 1.0) && near(first.needed_s, 3.9));
    assert_eq!((first.right, first.too_fast), (Some(true), true));
    assert_eq!(first.peers_right, Some(Share { right: 2, of: 2 }));
    assert_eq!(found.returns[1].right, Some(false));
    assert_eq!((found.right_too_fast, found.verdict), (1, "isolated"));
    assert!(returns::report(&data(), Some(2)).returns.is_empty());
}

#[test]
fn three_right_answers_too_fast_are_strong() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.marks = marks(&[11, 12, 13], &[11, 12, 13]);
        let mut more = switch(35_000, 38_000).to_vec();
        more.push(answer(38_500, 11));
        // Before Part 5 is shown: a third leave, back to question 1.
        attempt.events.splice(13..13, more);
    }
    let found = returns::report(&data, None);
    assert_eq!(found.returns.len(), 3);
    assert_eq!((found.right_too_fast, found.verdict), (3, "strong"));
}

#[test]
fn each_leave_shows_its_parts_and_the_minute_after() {
    let leaves = away::report(&data(), None);
    assert_eq!(leaves.len(), 4, "a blur and a hidden of each switch");
    let first = &leaves[0];
    assert_eq!(first.kind, Kind::Blur);
    assert_eq!(first.away_s, Some(10.0));
    let parts = (first.part_before.as_str(), first.part_after.as_deref());
    assert_eq!(parts, ("Reading Part 1", Some("Reading Part 1")));
    assert_eq!(first.last_answered.as_deref(), Some("Reading Part 1 q1"));
    assert_eq!(first.answers_next_60s, 4);
    assert!(away::report(&data(), Some(2)).is_empty());
}

#[test]
fn a_reload_within_ten_seconds_is_not_a_leave() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.events = vec![
            event(0, Kind::PageLoad),
            event(1_000, Kind::Hidden),
            event(5_000, Kind::PageLoad),
        ];
    }
    assert!(away::report(&data, None).is_empty());
}

#[test]
fn a_part_shows_its_stays_pace_and_peers() {
    let found = parts::report(&data(), None);
    assert_eq!(found.parts.len(), 3);
    let first = &found.parts[0];
    let stays = (first.stays.as_ref()).map(|stays| (stays.visits, stays.on_screen_s, stays.away_s));
    assert_eq!(stays, Some((1, 39.9, 20.0)));
    assert_eq!(first.first_answer_after_s, Some(9.9));
    assert_eq!(first.order, [1, 2, 3]);
    assert_eq!(first.gaps_s, [12.0, 12.5]);
    assert_eq!(first.questions[0].answer.as_deref(), Some("A"));
    let share = Some(Share { right: 2, of: 2 });
    assert_eq!(first.questions[2].peers_right, share);
    assert_eq!(found.review.as_ref().map(|review| review.visits), Some(0));
    let one = parts::report(&data(), Some(2));
    assert_eq!(one.parts.len(), 1);
    assert!(one.review.is_none());
}

#[test]
fn slower_on_questions_and_faster_on_texts_is_an_inversion() {
    let found = pace::report(&data(), None);
    assert_eq!(found.parts.len(), 2, "Writing is not read");
    let items = &found.parts[0];
    assert_eq!(
        (items.kind, items.seconds, items.peers),
        ("items", Some(2.3), 2)
    );
    assert_eq!((items.peers_median_s, items.index), (Some(1.5), Some(1.5)));
    let text = &found.parts[1];
    let numbers = (text.kind, text.seconds, text.peers, text.index);
    assert_eq!(numbers, ("text", Some(20.0), 1, Some(0.33)));
    assert_eq!(text.wpm, Some(396.0));
    assert_eq!(found.faster_than_native, ["Reading Part 5 396 wpm"]);
    assert_eq!(found.inversion.verdict, "yes");
    assert_eq!(found.inversion.peers_per_part, Some((1, 2)));
    let one = pace::report(&data(), Some(2));
    assert_eq!((one.parts.len(), one.inversion.verdict), (1, "yes"));
}

#[test]
fn without_peers_the_inversion_is_not_measurable() {
    let mut data = data();
    data.attempts.retain(|id, _| *id == 1);
    let found = pace::report(&data, None);
    assert_eq!(found.inversion.verdict, "not_measurable");
    assert_eq!(found.parts[0].index, None);
}

#[test]
fn a_window_lists_its_events_and_the_time_on_each_part() {
    let found = window::report(&data(), (10_500, 22_500), 0);
    assert_eq!(found.part_at_start, "Reading Part 1");
    let kinds: Vec<Kind> = found.events.iter().map(|moment| moment.kind).collect();
    let expected = [
        Kind::Blur,
        Kind::Hidden,
        Kind::Visible,
        Kind::Focus,
        Kind::Answer,
    ];
    assert_eq!(kinds, expected);
    assert_eq!(found.events[4].what, "Reading Part 1 q2");
    assert_eq!(found.on_screen.len(), 1);
    assert!(near(found.on_screen[0].seconds, 12.0));
    assert!(near(found.away_s, 10.0));
}

#[test]
fn a_part_is_finished_by_a_move_after_an_answer_or_the_hand_in() {
    let section_of = HashMap::from([(11, 1), (12, 1), (13, 1), (21, 2), (22, 2)]);
    let events = own().events;
    let moved = finished(&events, &section_of, None);
    assert_eq!(
        moved,
        [Finished {
            section_id: 1,
            at: 40_000
        }]
    );
    let all = finished(&events, &section_of, Some(70_000));
    assert_eq!(all.len(), 2);
    let last = [Finished {
        section_id: 2,
        at: 70_000,
    }];
    let part = [Reviewed {
        section_id: Some(1),
        at: 0,
    }];
    assert_eq!(unreviewed(&all, &part), last);
    let whole = [Reviewed {
        section_id: None,
        at: 65_000,
    }];
    assert_eq!(unreviewed(&all, &whole), last);
}

/// A `translated` at `at` into `lang`, seen by `signs`.
fn translation(at: i64, lang: Option<&str>, signs: &str) -> Placed {
    Placed {
        translated_to: lang.map(str::to_owned),
        detected_by: Some(signs.to_owned()),
        ..event(at, Kind::Translated)
    }
}

#[test]
fn answers_while_the_page_was_translated_are_listed() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.events.extend([
            translation(41_000, Some("ru"), "class,lang"),
            event(55_000, Kind::Untranslated),
            translation(65_000, None, "sentinel"),
            answer(66_000, 21),
            answer(67_000, 21),
        ]);
        attempt.events.sort_by_key(|event| event.at);
    }
    let found = translated::report(&data, None);
    assert_eq!(found.len(), 2);
    let first = &found[0];
    assert_eq!(first.lasted_s, Some(14.0));
    assert_eq!(first.ended_by, Some(Kind::Untranslated));
    assert_eq!(first.translated_to.as_deref(), Some("ru"));
    assert_eq!(first.detected_by, "class,lang");
    assert_eq!(first.answered_while_translated, ["Reading Part 5 q1"]);
    let second = &found[1];
    assert_eq!((second.lasted_s, second.ended_by), (None, None));
    assert_eq!(second.answered_while_translated, ["Reading Part 5 q1"]);
    assert!(translated::report(&data, Some(1)).is_empty());
    assert_eq!(translated::report(&data, Some(2)).len(), 2);
}

#[test]
fn a_translation_ends_at_a_page_load_and_counts_its_own_page_only() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        let other_page = Placed {
            page: "p2".to_owned(),
            ..translation(45_000, Some("uk"), "font")
        };
        attempt
            .events
            .extend([other_page, event(58_000, Kind::PageLoad)]);
        attempt.events.sort_by_key(|event| event.at);
    }
    let found = translated::report(&data, None);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ended_by, Some(Kind::PageLoad));
    assert_eq!(found[0].lasted_s, Some(13.0));
    assert!(
        found[0].answered_while_translated.is_empty(),
        "the answer at 50 s was on page p1"
    );
}
