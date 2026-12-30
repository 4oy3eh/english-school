//! Tests of the reports `writing`, `replay`, `devices` and `timeline` on
//! the made-up attempts of `tests.rs`: attempt 1 wrote `Writing Part 1`
//! (item 31) in four saves, with a pause of 12 s before the third.

use super::{
    Data, Placed, devices, every,
    replay::{self, MAX_SAVES},
    saves::Revision,
    tests::{answer, data, event, shown},
    window::MAX_EVENTS,
    writing,
};
use crate::integrity::events::{InputStats, Kind};

/// The text the four saves give.
const FINAL: &str = "Hi Ann, Hi! I am fine.";

/// A save at `at` ms: `del` removed at `pos`, then `ins`.
fn save(at: i64, pos: usize, del: usize, ins: &str) -> Revision {
    Revision {
        at,
        pos,
        del,
        ins: ins.to_owned(),
    }
}

/// The data with attempt 1's Writing saved four times: a greeting, a
/// sentence, after 12 s an insert in the middle, then a word replaced.
fn written() -> Data {
    let mut data = data();
    let saves = vec![
        save(1_000, 0, 0, "Dear Ann,"),
        save(3_000, 9, 0, " I am fine."),
        save(15_000, 9, 0, " Hi!"),
        save(16_000, 0, 4, "Hi"),
    ];
    data.revisions.insert(31, saves);
    data.answers.insert(31, FINAL.to_owned());
    data
}

/// The keyboard's counts for item 31: 10 typed, 2 words of 11 characters.
fn counts(at: i64) -> Placed {
    let stats = InputStats {
        typed: 10,
        words: 2,
        word_chars: 11,
        phrases: 0,
        phrase_chars: 0,
        replaced: 0,
        replaced_chars: 0,
    };
    Placed {
        item_id: Some(31),
        stats: Some(stats),
        ..event(at, Kind::InputStats)
    }
}

#[test]
fn writing_places_a_pause_in_the_text_as_it_stood() {
    let mut data = written();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.events.push(counts(16_500));
    }
    let texts = writing::report(&data, None);
    assert_eq!(texts.len(), 1);
    let text = &texts[0];
    assert!(text.exact);
    assert_eq!((text.chars, text.saves), (22, 4));
    assert_eq!(
        text.chars_per_typing_minute,
        Some(440.0),
        "22 chars in 3 s of typing"
    );
    let largest = text
        .largest_insert
        .as_ref()
        .map(|insert| (insert.chars, insert.save));
    assert_eq!(largest, Some((11, 2)));
    assert_eq!((text.deleted_chars, text.deleting_saves), (4, 1));
    assert_eq!(text.pauses.len(), 1);
    let pause = &text.pauses[0];
    assert_eq!((pause.seconds, pause.at), (12.0, 3_000));
    assert_eq!(pause.context.as_deref(), Some("…Dear Ann, ▮  I am fine.…"));
    assert_eq!(pause.then_deletes, None);
    let gaps = text
        .short_gaps
        .as_ref()
        .map(|gaps| (gaps.median_s, gaps.count));
    assert_eq!(gaps, Some((1.5, 2)));
    let keyboard = text
        .keyboard
        .as_ref()
        .map(|keys| (keys.typed, keys.whole_percent));
    assert_eq!(
        keyboard,
        Some((10, 50)),
        "11 of 22 characters came as words"
    );
    assert_eq!(text.truncated, None);
    assert!(
        writing::report(&data, Some(1)).is_empty(),
        "no Writing in part 1"
    );
}

#[test]
fn writing_says_when_the_saves_stop_short_of_the_answer() {
    let mut data = written();
    data.answers.insert(31, format!("{FINAL} More."));
    let texts = writing::report(&data, None);
    let note = texts.first().and_then(|text| text.truncated.as_deref());
    assert!(note.is_some_and(|note| note.contains("22 chars") && note.contains("28")));
}

#[test]
fn writing_without_saves_places_pauses_by_the_share_of_typing() {
    let mut data = data();
    data.answers.insert(31, "abcdefghij".to_owned());
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.events.extend([
            answer(100_000, 31),
            answer(102_000, 31),
            answer(120_000, 31),
        ]);
    }
    let texts = writing::report(&data, None);
    let text = &texts[0];
    assert!(!text.exact);
    assert_eq!((text.chars, text.saves), (10, 3));
    assert_eq!(text.chars_per_typing_minute, Some(300.0));
    assert_eq!(text.pauses.len(), 1);
    assert_eq!(text.pauses[0].at, 102_000);
    assert_eq!(text.pauses[0].context.as_deref(), Some("…abcdefghij ▮ …"));
}

#[test]
fn replay_lists_each_save_and_the_text_at_a_pause() {
    let data = written();
    let found = replay::report(&data, Some(31), None, 0);
    assert_eq!(found.more_saves, 0);
    let answer = &found.answers[0];
    assert_eq!((answer.saves, answer.chars), (4, 22));
    let lines = &answer.lines;
    assert_eq!(lines.len(), 4);
    assert_eq!((lines[0].gap_s, lines[0].deleted.as_deref()), (0.0, None));
    assert_eq!(lines[0].text_at_pause, None);
    assert_eq!(lines[2].gap_s, 12.0);
    assert_eq!(
        lines[2].text_at_pause.as_deref(),
        Some("…Dear Ann, ▮  I am fine.…")
    );
    assert_eq!(lines[3].deleted.as_deref(), Some("Dear"));
    assert_eq!(lines[3].inserted.as_deref(), Some("Hi"));
    let every = replay::report(&data, None, None, 0);
    assert_eq!(every.answers.len(), 1, "only item 31 has saves");
    assert!(replay::report(&data, None, Some(1), 0).answers.is_empty());
}

#[test]
fn replay_stops_at_its_limit_and_counts_the_rest() {
    let mut data = data();
    let many: Vec<Revision> = (0..=MAX_SAVES)
        .map(|index| {
            let at = i64::try_from(index).unwrap_or_default() * 1_000;
            save(at, index, 0, "a")
        })
        .collect();
    data.revisions.insert(31, many);
    let found = replay::report(&data, None, None, 0);
    assert_eq!(found.answers[0].lines.len(), MAX_SAVES);
    assert_eq!(found.more_saves, 1);
    let rest = replay::report(&data, None, None, MAX_SAVES);
    assert_eq!((rest.skipped, rest.more_saves), (MAX_SAVES, 0));
    let lines = &rest.answers[0].lines;
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].save, lines[0].gap_s), (MAX_SAVES + 1, 1.0));
}

#[test]
fn replay_without_item_lists_the_writing_and_names_the_rest() {
    let mut data = written();
    data.revisions.insert(21, vec![save(5_000, 0, 0, "B")]);
    let found = replay::report(&data, None, None, 0);
    let listed: Vec<i64> = found.answers.iter().map(|one| one.item_id).collect();
    assert_eq!(listed, [31], "a choice spends no lines");
    assert_eq!(found.not_listed, ["Reading Part 5 q1 (item 21, 1 saves)"]);
    let part = replay::report(&data, None, Some(2), 0);
    let listed: Vec<i64> = part.answers.iter().map(|one| one.item_id).collect();
    assert_eq!(listed, [21], "a part named lists its answers");
    assert_eq!(part.not_listed, Vec::<String>::new());
}

/// A row of a browser's event.
fn row(attempt: i64, kind: &str, device: &str) -> devices::Row {
    devices::Row {
        attempt_id: attempt,
        test_id: if attempt == 1 { 7 } else { 9 },
        username: if attempt == 1 { "ann" } else { "sister" }.to_owned(),
        kind: kind.to_owned(),
        device: device.to_owned(),
        user_agent: (kind == "page_load").then(|| "Mozilla/5.0 X".to_owned()),
        model: None,
        screen: None,
    }
}

#[test]
fn devices_show_the_screen_and_the_other_attempts_on_a_browser() {
    let phone = "abcdefghijklmnop";
    let info = devices::Row {
        model: Some("Pixel 7".to_owned()),
        screen: Some((412, 915, 263)),
        ..row(5, "device_info", phone)
    };
    let rows = [
        row(5, "page_load", phone),
        info,
        row(1, "page_load", phone),
        row(1, "page_load", "zzzzzzzz"),
        row(1, "page_load", "zzzzzzzz"),
    ];
    let found = devices::report(1, &rows);
    assert_eq!(found.len(), 2);
    let first = &found[0];
    assert_eq!(first.device, "abcdefghijkl");
    assert_eq!(
        first.screen, "412x915 @2.63 Pixel 7",
        "the info came in another attempt"
    );
    assert_eq!((first.page_loads, first.agents.len()), (1, 1));
    let others: Vec<(i64, &str, usize)> = (first.other_attempts.iter())
        .map(|other| (other.attempt_id, other.username.as_str(), other.page_loads))
        .collect();
    assert_eq!(others, [(5, "sister", 1)]);
    let second = &found[1];
    assert_eq!(second.screen, "no device info");
    assert_eq!(second.page_loads, 2);
    assert!(second.other_attempts.is_empty());
}

#[test]
fn the_timeline_lists_every_event_with_its_gap_and_screen() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        let translated = Placed {
            translated_to: Some("ru".to_owned()),
            detected_by: Some("class".to_owned()),
            ..event(41_000, Kind::Translated)
        };
        attempt.events.push(translated);
        attempt.events.sort_by_key(|event| event.at);
    }
    let found = every::report(&data, None, 0);
    assert_eq!(found.events.len(), data.own().events.len());
    assert_eq!(found.more_events, 0);
    let first = &found.events[0];
    assert_eq!(
        (first.kind, first.on_screen.as_str()),
        (Kind::PageLoad, "loading")
    );
    let second = &found.events[1];
    assert_eq!(
        (second.gap_s, second.on_screen.as_str()),
        (0.1, "Reading Part 1")
    );
    let marked: Vec<i64> = (found.events.iter())
        .filter(|line| line.translated)
        .map(|line| line.at)
        .collect();
    assert_eq!(
        marked,
        [50_000, 60_000],
        "the answers after the translation"
    );
    let part = every::report(&data, Some(2), 0);
    let kinds: Vec<Kind> = part.events.iter().map(|line| line.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Part, Kind::Translated, Kind::Answer, Kind::Answer]
    );
}

#[test]
fn the_timeline_stops_at_its_limit_and_counts_the_rest() {
    let mut data = data();
    if let Some(attempt) = data.attempts.get_mut(&1) {
        attempt.events = (0..=MAX_EVENTS)
            .map(|index| shown(i64::try_from(index).unwrap_or_default() * 10, 1))
            .collect();
    }
    let found = every::report(&data, None, 0);
    assert_eq!(found.events.len(), MAX_EVENTS);
    assert_eq!(found.more_events, 1);
    let rest = every::report(&data, None, MAX_EVENTS);
    assert_eq!(
        (rest.skipped, rest.events.len(), rest.more_events),
        (MAX_EVENTS, 1, 0)
    );
    let last = i64::try_from(MAX_EVENTS).unwrap_or_default() * 10;
    assert_eq!(rest.events[0].at, last, "the event after those skipped");
}
