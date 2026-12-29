//! Tests of screening on made-up attempts: each sign on an attempt built
//! to trip it, and a clean attempt that trips none. The attempt screened
//! is 1; peers are 2 and up. Times are milliseconds from 0.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use super::{
    super::{Attempt, Data, Item, Mark, Placed},
    Extra, Flag, Revision, Tier, screen,
};
use crate::integrity::events::Kind;

/// A question with three options, `correct` the right one.
fn choice(prompt: &str, correct: &str) -> Value {
    json!({ "id": "q", "prompt": prompt, "correct": correct,
            "options": [{ "key": "A", "text": "one" }, { "key": "B", "text": "two" },
                        { "key": "C", "text": "three" }] })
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
fn event(at: i64, kind: Kind) -> Placed {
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
fn answer(at: i64, item: i64) -> Placed {
    Placed {
        item_id: Some(item),
        ..event(at, Kind::Answer)
    }
}

/// A move to part `section` at `at`.
fn shown(at: i64, section: i64) -> Placed {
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

/// Reading Part 1 (section 1): `count` questions 11, 12, … whose keys go
/// A, B, C, A, …
fn part_one(count: i64) -> HashMap<i64, Item> {
    (0..count)
        .map(|index| {
            let key = ["A", "B", "C"][usize::try_from(index % 3).unwrap_or(0)];
            let prompt = format!("Which sign says number {index}");
            let position = i32::try_from(index).unwrap_or(0);
            let content = choice(&prompt, key);
            (
                11 + index,
                item(1, position, "Reading Part 1", "reading", content),
            )
        })
        .collect()
}

/// An attempt of test 7 at `items` with `events`, first views `seen`
/// and the `right` questions.
fn attempt(items: &[i64], events: Vec<Placed>, seen: &[(i64, i64)], right: &[i64]) -> Attempt {
    Attempt {
        test_id: 7,
        items: items.to_vec(),
        events,
        seen: seen.iter().copied().collect(),
        marks: marks(items, right),
        ..Attempt::default()
    }
}

/// The data of `attempts` (1 screened) over `items`.
fn data(items: HashMap<i64, Item>, attempts: Vec<(i64, Attempt)>) -> Data {
    let titles = (items.values())
        .map(|item| (item.section_id, item.title.clone()))
        .collect();
    Data {
        attempt: 1,
        items,
        titles,
        texts: HashMap::new(),
        attempts: attempts.into_iter().collect::<BTreeMap<_, _>>(),
        answers: HashMap::new(),
        ..Data::default()
    }
}

/// Answers by attempt, then item.
fn given(list: &[(i64, i64, &str)]) -> Extra {
    let mut extra = Extra::default();
    for (attempt, item, text) in list {
        let answers = extra.answers.entry(*attempt).or_default();
        answers.insert(*item, (*text).to_owned());
    }
    extra
}

/// The flag `code` among `flags`.
fn find<'a>(flags: &'a [Flag], code: &str) -> Option<&'a Flag> {
    flags.iter().find(|flag| flag.code == code)
}

/// The number `name` of `flag`.
fn number(flag: &Flag, name: &str) -> f64 {
    flag.numbers.get(name).copied().unwrap_or(f64::NAN)
}

/// Three questions answered at an uneven pace, two right: nothing to see.
#[test]
fn a_clean_attempt_trips_nothing() {
    let items = [11, 12, 13];
    let events = vec![
        event(0, Kind::PageLoad),
        shown(100, 1),
        answer(20_000, 11),
        answer(45_000, 12),
        answer(80_000, 13),
    ];
    let own = attempt(&items, events, &[(1, 100)], &[11, 12]);
    let found = data(part_one(3), vec![(1, own)]);
    let extra = given(&[(1, 11, "A"), (1, 12, "B"), (1, 13, "A")]);
    let flags = screen(&found, &extra);
    assert!(flags.is_empty(), "{flags:?}");
}

#[test]
fn three_leaves_are_a_suspicion() {
    let items = [11];
    let mut events = vec![event(0, Kind::PageLoad), shown(100, 1)];
    for start in [10_000, 30_000, 50_000] {
        events.extend(switch(start, start + 5_000));
    }
    events.push(answer(70_000, 11));
    let found = data(part_one(1), vec![(1, attempt(&items, events, &[], &[11]))]);
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "leaves_3_plus").expect("three leaves");
    assert_eq!(flag.tier, Tier::Suspicion);
    assert_eq!(
        number(flag, "leaves"),
        3.0,
        "blur and hidden of one switch once"
    );
    assert_eq!(number(flag, "away_s"), 15.0);
}

/// Questions 12 and 13 answered right within a second of coming back,
/// with no time to read them before leaving; `twice` false stops after
/// the first.
fn returns(twice: bool) -> Vec<Flag> {
    let items = [11, 12, 13];
    let mut events = vec![event(0, Kind::PageLoad), shown(100, 1), answer(30_000, 11)];
    events.extend(switch(31_000, 41_000));
    events.push(answer(41_500, 12));
    if twice {
        events.extend(switch(42_000, 52_000));
        events.push(answer(52_500, 13));
    } else {
        events.push(answer(90_000, 13));
    }
    let own = attempt(&items, events, &[], &items);
    screen(&data(part_one(3), vec![(1, own)]), &Extra::default())
}

#[test]
fn a_right_answer_too_fast_after_a_return_is_a_suspicion_twice_an_annul() {
    let once = returns(false);
    let flag = find(&once, "fast_return").expect("one fast return");
    assert_eq!(
        (flag.tier, number(flag, "right_too_fast")),
        (Tier::Suspicion, 1.0)
    );
    assert_eq!(flag.part_id, Some(1));
    let twice = returns(true);
    let flag = find(&twice, "fast_return").expect("two fast returns");
    assert_eq!((flag.tier, number(flag, "in_a_row")), (Tier::Annul, 2.0));
}

#[test]
fn a_refused_paste_shows_its_text_and_whether_it_was_typed_in() {
    let gap = json!({ "id": "g", "prompt": "The shop opens on ___.", "accepted": ["Monday"] });
    let items = HashMap::from([(21, item(2, 0, "Reading Part 4", "reading", gap))]);
    let refused = Placed {
        item_id: Some(21),
        chars: Some(7),
        refused_text: Some("Tuesday".to_owned()),
        ..event(5_000, Kind::PasteBlocked)
    };
    let events = vec![event(0, Kind::PageLoad), refused, answer(9_000, 21)];
    let found = data(items, vec![(1, attempt(&[21], events, &[], &[]))]);
    let flags = screen(&found, &given(&[(1, 21, "tuesday")]));
    let flag = find(&flags, "refused_paste").expect("a refused paste");
    assert_eq!(flag.tier, Tier::Suspicion);
    assert_eq!(number(flag, "largest_chars"), 7.0);
    assert_eq!(
        number(flag, "in_final_answer"),
        1.0,
        "typed in by hand after the refusal"
    );
    assert_eq!(flag.texts, ["Tuesday"]);
}

#[test]
fn a_big_insert_or_a_scripted_one_annuls_a_short_one_does_not() {
    let writing = json!({ "id": "w", "prompt": "Write 25 words.", "word_min": 25 });
    let items = HashMap::from([(31, item(3, 0, "Writing Part 1", "writing", writing))]);
    let insert = |at: i64, chars: i32, scripted: bool| Placed {
        item_id: Some(31),
        chars: Some(chars),
        scripted: Some(scripted),
        detail: "insertReplacementText".to_owned(),
        ..event(at, Kind::Insert)
    };
    let short = vec![event(0, Kind::PageLoad), insert(1_000, 6, false)];
    let found = data(items.clone(), vec![(1, attempt(&[31], short, &[], &[]))]);
    assert!(
        screen(&found, &Extra::default()).is_empty(),
        "a keyboard's suggestion"
    );
    let own = Placed {
        kind: Kind::Paste,
        detail: "insertText".to_owned(),
        ..insert(1_000, 120, false)
    };
    let found = data(
        items.clone(),
        vec![(
            1,
            attempt(&[31], vec![event(0, Kind::PageLoad), own], &[], &[]),
        )],
    );
    assert!(
        screen(&found, &Extra::default()).is_empty(),
        "the student's own text of the page, by the keyboard"
    );
    let big = vec![
        event(0, Kind::PageLoad),
        insert(1_000, 120, false),
        insert(2_000, 3, true),
    ];
    let found = data(items, vec![(1, attempt(&[31], big, &[], &[]))]);
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "text_without_typing").expect("a big insert");
    assert_eq!(flag.tier, Tier::Annul);
    assert_eq!(
        (number(flag, "largest_chars"), number(flag, "scripted")),
        (120.0, 1.0)
    );
}

#[test]
fn a_silent_part_then_nearly_all_right_is_a_suspicion() {
    let items = [11, 12, 13];
    let events = vec![
        event(0, Kind::PageLoad),
        shown(100, 1),
        answer(70_000, 11),
        answer(80_000, 12),
        answer(95_000, 13),
    ];
    let found = data(
        part_one(3),
        vec![(1, attempt(&items, events, &[(1, 100)], &items))],
    );
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "silent_part").expect("a silent part");
    assert_eq!((flag.tier, flag.part_id), (Tier::Suspicion, Some(1)));
    assert_eq!(number(flag, "silence_s"), 69.9);
}

#[test]
fn a_burst_of_right_answers_after_a_silence_annuls() {
    let items = [11, 12, 13, 14, 15, 16];
    let mut events = vec![event(0, Kind::PageLoad), shown(100, 1), answer(10_000, 11)];
    events.extend((12..=16).map(|item| answer(140_000 + (item - 12) * 3_000, item)));
    let found = data(
        part_one(6),
        vec![(1, attempt(&items, events, &[(1, 100)], &items))],
    );
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "burst_after_silence").expect("a burst");
    assert_eq!(flag.tier, Tier::Annul);
    assert_eq!(
        (number(flag, "silence_s"), number(flag, "answers")),
        (130.0, 5.0)
    );
}

/// Reading Part 1's three questions and a Reading Part 5 text of `words`
/// words with two questions (21, 22).
fn with_text(words: usize) -> (HashMap<i64, Item>, HashMap<i64, String>) {
    let mut items = part_one(3);
    items.insert(
        21,
        item(
            2,
            0,
            "Reading Part 5",
            "reading",
            choice("Why did Tom go", "A"),
        ),
    );
    items.insert(
        22,
        item(
            2,
            1,
            "Reading Part 5",
            "reading",
            choice("What did he find", "B"),
        ),
    );
    let text = vec!["river"; words].join(" ");
    (items, HashMap::from([(2, text)]))
}

/// An attempt: Part 1's answers `gap` apart from 0, then Part 5 shown and
/// its two answers, the last `text_ms` after it was shown.
fn paced(gap: i64, text_ms: i64) -> Attempt {
    let shown_at = 4 * gap;
    let events = vec![
        event(0, Kind::PageLoad),
        shown(0, 1),
        answer(gap, 11),
        answer(2 * gap, 12),
        answer(3 * gap, 13),
        shown(shown_at, 2),
        answer(shown_at + text_ms / 2, 21),
        answer(shown_at + text_ms, 22),
    ];
    let items = [11, 12, 13, 21, 22];
    attempt(&items, events, &[(1, 0), (2, shown_at)], &items)
}

#[test]
fn slow_questions_and_a_text_read_faster_than_a_native_show() {
    let (items, texts) = with_text(300);
    let mut attempts = vec![(1, paced(20_000, 30_000))];
    attempts.extend((2..=4).map(|peer| (peer, paced(10_000, 300_000))));
    let found = Data {
        texts,
        ..data(items, attempts)
    };
    let flags = screen(&found, &Extra::default());
    let inversion = find(&flags, "pace_inversion").expect("a pace inversion");
    assert_eq!(inversion.tier, Tier::Suspicion);
    assert_eq!(number(inversion, "items_index"), 2.0);
    let native = find(&flags, "faster_than_native").expect("faster than a native");
    assert_eq!(
        (native.tier, native.part_id),
        (Tier::Annul, Some(2)),
        "a native needs 76 s for 300 words"
    );

    let (items, texts) = with_text(150);
    let found = Data {
        texts,
        ..data(items, vec![(1, paced(20_000, 15_000))])
    };
    let flags = screen(&found, &Extra::default());
    let native = find(&flags, "faster_than_native").expect("a short text");
    assert_eq!(native.tier, Tier::Suspicion, "a native needs 38 s");
}

#[test]
fn the_hard_part_right_and_the_easy_one_wrong_show() {
    let mut items = part_one(3);
    for (position, id) in (0..).zip(41..=43) {
        let content = choice(&format!("What does Ann think {id}"), "A");
        items.insert(id, item(4, position, "Reading Part 3", "reading", content));
    }
    let all = [11, 12, 13, 41, 42, 43];
    let mut attempts = vec![(1, attempt(&all, Vec::new(), &[], &[41, 42, 43]))];
    attempts.extend((2..=4).map(|peer| (peer, attempt(&all, Vec::new(), &[], &[11, 12, 13]))));
    let flags = screen(&data(items, attempts), &Extra::default());
    let hard = find(&flags, "hard_over_easy").expect("hard over easy");
    assert_eq!((hard.tier, hard.part_id), (Tier::Suspicion, Some(4)));
    let strong = find(&flags, "strong_and_weak").expect("strong and weak");
    assert_eq!(strong.part_id, Some(4), "the strong part to inspect");
    assert_eq!(number(strong, "weak_share"), 0.0);
}

#[test]
fn many_moves_between_parts_against_the_peers_show() {
    let mut items = part_one(1);
    items.insert(
        21,
        item(
            2,
            0,
            "Reading Part 2",
            "reading",
            choice("Who likes tea", "B"),
        ),
    );
    let back_and_forth = (0..20)
        .map(|step| shown(step * 1_000, 1 + step % 2))
        .collect();
    let mut attempts = vec![(1, attempt(&[11, 21], back_and_forth, &[], &[]))];
    attempts.extend((2..=4).map(|peer| {
        let once = vec![shown(0, 1), shown(60_000, 2)];
        (peer, attempt(&[11, 21], once, &[], &[]))
    }));
    let flags = screen(&data(items, attempts), &Extra::default());
    let flag = find(&flags, "many_moves").expect("many moves");
    assert_eq!(flag.tier, Tier::Suspicion);
    assert_eq!(
        (number(flag, "moves"), number(flag, "peers_median")),
        (19.0, 1.0)
    );
}

/// A save at `at`: the text `text` replacing `before` characters.
fn save(at: i64, before: usize, text: &str) -> Revision {
    Revision {
        at,
        pos: 0,
        del: before,
        ins: text.to_owned(),
    }
}

#[test]
fn answers_fixed_from_wrong_to_right_on_a_return_show() {
    let items = [11, 12, 13];
    let mut extra = Extra::default();
    let visit = |back: bool| {
        let mut events = vec![shown(0, 1), shown(30_000, 2)];
        if back {
            events.push(shown(60_000, 1));
        }
        events.push(event(90_000, Kind::Focus));
        events
    };
    let mut attempts = vec![(1, attempt(&items, visit(true), &[], &items))];
    for (item, key) in [(11, "A"), (12, "B"), (13, "C")] {
        extra
            .revisions
            .insert((1, item), vec![save(10_000, 0, "X"), save(65_000, 1, key)]);
        for peer in 2..=4 {
            extra
                .revisions
                .insert((peer, item), vec![save(10_000, 0, key)]);
        }
    }
    attempts.extend((2..=4).map(|peer| (peer, attempt(&items, visit(false), &[], &items))));
    let flags = screen(&data(part_one(3), attempts), &extra);
    let flag = find(&flags, "fixed_on_return").expect("fixed on return");
    assert_eq!(flag.tier, Tier::Suspicion);
    assert_eq!(
        (number(flag, "fixed"), number(flag, "peers_p90")),
        (3.0, 0.0)
    );
}

#[test]
fn an_even_pace_with_nearly_all_right_is_a_suspicion() {
    let items: Vec<i64> = (11..=19).collect();
    let mut events = vec![event(0, Kind::PageLoad), shown(0, 1)];
    events.extend((0..9).map(|index| answer(10_000 * (index + 1), 11 + index)));
    let found = data(
        part_one(9),
        vec![(1, attempt(&items, events, &[(1, 0)], &items))],
    );
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "even_pace").expect("an even pace");
    assert_eq!((flag.tier, number(flag, "cv")), (Tier::Suspicion, 0.0));
}

#[test]
fn answers_one_box_off_show() {
    let items = [11, 12, 13, 14, 15];
    let found = data(
        part_one(5),
        vec![(1, attempt(&items, Vec::new(), &[], &[]))],
    );
    let extra = given(&[
        (1, 11, "B"),
        (1, 12, "C"),
        (1, 13, "A"),
        (1, 14, "B"),
        (1, 15, "A"),
    ]);
    let flags = screen(&found, &extra);
    let flag = find(&flags, "shifted_answers").expect("shifted answers");
    assert_eq!(flag.tier, Tier::Suspicion);
    assert_eq!((number(flag, "shifted"), number(flag, "pairs")), (4.0, 4.0));
}

#[test]
fn right_answers_clicked_too_fast_to_read_are_beyond_chance() {
    let items: Vec<i64> = (11..=18).collect();
    let mut events = vec![event(0, Kind::PageLoad), shown(0, 1)];
    events.extend((0..8).map(|index| answer(1_000 * (index + 1), 11 + index)));
    let found = data(
        part_one(8),
        vec![(1, attempt(&items, events, &[(1, 0)], &items))],
    );
    let flags = screen(&found, &Extra::default());
    let flag = find(&flags, "beyond_chance").expect("beyond chance");
    assert_eq!(flag.tier, Tier::Annul);
    let probability = number(flag, "probability");
    assert!(
        (probability - 3.0_f64.powi(-8)).abs() < 1e-9,
        "{probability}"
    );
}

#[test]
fn rare_wrong_answers_shared_with_another_attempt_annul() {
    let items = [11, 12, 13];
    let mut attempts = Vec::new();
    let mut extra = Extra::default();
    for id in 1..=5 {
        let copied = id <= 2;
        let events = (items.iter())
            .map(|item| answer(id * 1_000 + item * 10_000, *item))
            .collect();
        let right: &[i64] = if copied { &[] } else { &items };
        attempts.push((id, attempt(&items, events, &[], right)));
        for (item, key) in [(11, "A"), (12, "B"), (13, "C")] {
            let text = if copied { "x" } else { key };
            let answers = extra.answers.entry(id).or_default();
            answers.insert(item, text.to_owned());
        }
    }
    extra.students.insert(2, (102, "peer".to_owned()));
    let flags = screen(&data(part_one(3), attempts), &extra);
    let flag = find(&flags, "shared_rare_wrong").expect("shared rare wrong answers");
    assert_eq!(flag.tier, Tier::Annul);
    assert_eq!(
        (
            number(flag, "rare_wrong"),
            number(flag, "other_student_id"),
            number(flag, "answered_first")
        ),
        (3.0, 102.0, 3.0)
    );
    assert!(flag.evidence.contains("peer"), "{}", flag.evidence);
}

/// A Writing text of 60 words typed in 12 saves `gap` ms apart, each
/// adding five words at its end, marked `awarded` of 5.
fn typed(gap: i64, awarded: Option<f64>) -> Vec<Flag> {
    let writing = json!({ "id": "w", "prompt": "Write 25 words.", "word_min": 25 });
    let items = HashMap::from([(31, item(3, 0, "Writing Part 1", "writing", writing))]);
    let chunk = "we went to the park ";
    let saves = (0..12)
        .map(|index| Revision {
            at: index * gap,
            pos: usize::try_from(index).unwrap_or(0) * chunk.len(),
            del: 0,
            ins: chunk.to_owned(),
        })
        .collect();
    let mut own = attempt(&[31], Vec::new(), &[], &[]);
    let mark = Mark {
        awarded,
        max: 5.0,
        by_key: None,
    };
    own.marks.insert(31, mark);
    let mut extra = Extra::default();
    extra.revisions.insert((1, 31), saves);
    screen(&data(items, vec![(1, own)]), &extra)
}

#[test]
fn a_long_text_with_no_pause_and_no_revising_annuls_at_a_high_mark() {
    let flags = typed(5_000, Some(4.5));
    let flag = find(&flags, "writing_no_pause").expect("no pause");
    assert_eq!(flag.tier, Tier::Annul);
    assert_eq!(
        (number(flag, "words"), number(flag, "longest_pause_s")),
        (60.0, 5.0)
    );
    let unmarked = typed(5_000, None);
    assert_eq!(
        find(&unmarked, "writing_no_pause").map(|flag| flag.tier),
        Some(Tier::Suspicion)
    );
    assert!(typed(25_000, Some(4.5)).is_empty(), "pauses of 25 s");
    assert!(typed(5_000, Some(2.0)).is_empty(), "a low mark");
}

/// A `translated` at `at` into Russian.
fn translation(at: i64) -> Placed {
    Placed {
        translated_to: Some("ru".to_owned()),
        detected_by: Some("class,lang".to_owned()),
        ..event(at, Kind::Translated)
    }
}

#[test]
fn answers_while_the_page_was_translated_annul_a_translation_alone_is_a_suspicion() {
    let items = [11, 12, 13];
    let read_only = vec![
        event(0, Kind::PageLoad),
        shown(100, 1),
        translation(5_000),
        event(35_000, Kind::Untranslated),
        answer(50_000, 11),
        answer(70_000, 12),
        answer(95_000, 13),
    ];
    let own = attempt(&items, read_only, &[(1, 100)], &[11, 12]);
    let flags = screen(&data(part_one(3), vec![(1, own)]), &Extra::default());
    let flag = find(&flags, "page_translated").expect("a translation");
    assert_eq!((flag.tier, flag.part_id), (Tier::Suspicion, None));
    assert_eq!(
        (
            number(flag, "translated_s"),
            number(flag, "answered_meanwhile")
        ),
        (30.0, 0.0)
    );
    let answered = vec![
        event(0, Kind::PageLoad),
        shown(100, 1),
        answer(20_000, 11),
        translation(30_000),
        answer(45_000, 12),
        answer(46_000, 12),
        event(60_000, Kind::Untranslated),
        translation(70_000),
        answer(80_000, 13),
    ];
    let own = attempt(&items, answered, &[(1, 100)], &[11, 12]);
    let flags = screen(&data(part_one(3), vec![(1, own)]), &Extra::default());
    let flag = find(&flags, "page_translated").expect("answers while translated");
    assert_eq!(flag.tier, Tier::Annul);
    assert_eq!(
        (
            number(flag, "translations"),
            number(flag, "answered_meanwhile"),
            number(flag, "never_ended"),
        ),
        (2.0, 2.0, 1.0)
    );
    assert!(
        flag.evidence
            .ends_with("Reading Part 1 q2, Reading Part 1 q3."),
        "each answered once, q1 before the translation left out: {}",
        flag.evidence
    );
}
