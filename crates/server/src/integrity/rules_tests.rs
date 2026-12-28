//! Tests of the integrity rules on recorded event sequences.

use std::collections::HashMap;

use super::{
    events::Kind,
    read::RecordedEvent,
    rules::{EventRef, Finding, Flag, Severity, evaluate},
};

/// Builds the events of one page load, numbering them in order.
struct Page {
    /// The page load's id.
    id: &'static str,
    /// Its events so far.
    events: Vec<RecordedEvent>,
}

impl Page {
    /// A page load `id` opened in browser `device` at 0 ms.
    fn open(id: &'static str, device: &str) -> Self {
        let page = Self {
            id,
            events: Vec::new(),
        };
        page.with(Kind::PageLoad, 0, |event| {
            event.device = Some(device.to_owned());
        })
    }

    /// Adds an event of `kind` at `page_ms`, changed by `fill`.
    fn with(mut self, kind: Kind, page_ms: i64, fill: impl FnOnce(&mut RecordedEvent)) -> Self {
        let mut event = RecordedEvent {
            kind,
            page: self.id.to_owned(),
            seq: i32::try_from(self.events.len()).unwrap_or(i32::MAX),
            page_ms,
            item_id: None,
            chars: None,
            refused_text: None,
            input_type: None,
            scripted: None,
            device: None,
            user_agent: None,
            section_id: None,
            model: None,
            screen_w: None,
            screen_h: None,
            dpr_pct: None,
            para_from: None,
            para_to: None,
            input_stats: None,
            translated_to: None,
            detected_by: None,
            received_at: "2026-12-23T10:00:00Z".to_owned(),
            received_ms: 0,
        };
        fill(&mut event);
        self.events.push(event);
        self
    }

    /// Adds an event of `kind` at `page_ms`.
    fn at(self, kind: Kind, page_ms: i64) -> Self {
        self.with(kind, page_ms, |_| ())
    }

    /// Adds an answer to `item` at `page_ms`.
    fn answer(self, item: i64, page_ms: i64) -> Self {
        self.with(Kind::Answer, page_ms, |event| event.item_id = Some(item))
    }

    /// Leaves the tab at `from_ms` and comes back at `to_ms` (a blur, the
    /// page hidden, then visible and the focus back).
    fn leave(self, from_ms: i64, to_ms: i64) -> Self {
        self.at(Kind::Blur, from_ms)
            .at(Kind::Hidden, from_ms + 1)
            .at(Kind::Visible, to_ms - 1)
            .at(Kind::Focus, to_ms)
    }
}

/// The events of `pages`, in order.
fn events(pages: Vec<Page>) -> Vec<RecordedEvent> {
    pages.into_iter().flat_map(|page| page.events).collect()
}

/// The flags of `pages` with no saved answers.
fn flags(pages: Vec<Page>) -> Vec<Flag> {
    evaluate(&events(pages), &HashMap::new())
}

/// The reference of event `seq` on page `page`.
fn at(page: &str, seq: i32) -> EventRef {
    EventRef {
        page: page.to_owned(),
        seq,
    }
}

/// A student who answers `answered` questions 30 s apart, the first
/// `fast` of them right after a short leave (5 s away, back 1 s before).
fn answers_after_leaves(answered: i64, fast: i64) -> Page {
    let mut page = Page::open("page-a", "device-a");
    for item in 0..answered {
        let answer_ms = (item + 1) * 30_000;
        if item < fast {
            page = page.leave(answer_ms - 6_000, answer_ms - 1_000);
        }
        page = page.answer(item, answer_ms);
    }
    page
}

#[test]
fn an_honest_attempt_has_no_flags() {
    let page = Page::open("page-a", "device-a")
        .answer(1, 20_000)
        .answer(2, 40_000)
        .with(Kind::Paste, 50_000, |event| event.chars = Some(80))
        // The student's own text of the page, put in by the keyboard.
        .with(Kind::Paste, 52_000, |event| {
            event.item_id = Some(3);
            event.chars = Some(300);
            event.input_type = Some("insertText".to_owned());
            event.scripted = Some(false);
        })
        .with(Kind::PasteBlocked, 55_000, |event| event.chars = Some(12))
        .leave(60_000, 63_000)
        .answer(3, 90_000);
    assert_eq!(flags(vec![page]), Vec::new());
}

#[test]
fn answering_after_every_return_is_strong_with_the_leaves_and_answers() {
    let found = flags(vec![answers_after_leaves(6, 6)]);
    let first = found.first().expect("a flag");
    assert_eq!(first.severity, Severity::Strong);
    assert_eq!(
        first.finding,
        Finding::SystematicTabSwitching {
            fast: 6,
            answered: 6,
            leaves: 6,
        }
    );
    // The first leave began with the blur (1), ended with the focus (4),
    // and the answer came next (5).
    assert_eq!(
        first.events[..3],
        [at("page-a", 1), at("page-a", 4), at("page-a", 5)]
    );
}

#[test]
fn a_quarter_of_answers_after_returns_is_medium_and_fewer_are_weak() {
    let medium = flags(vec![answers_after_leaves(12, 3)]);
    assert_eq!(medium[0].severity, Severity::Medium);
    assert!(matches!(
        medium[0].finding,
        Finding::SystematicTabSwitching {
            fast: 3,
            answered: 12,
            ..
        }
    ));
    let weak = flags(vec![answers_after_leaves(13, 3)]);
    let fast = weak
        .iter()
        .find(|flag| matches!(flag.finding, Finding::FastAnswerAfterReturn { .. }))
        .expect("a weak flag");
    assert_eq!(fast.severity, Severity::Weak);
    let too_few = flags(vec![answers_after_leaves(4, 4)]);
    assert!(matches!(
        too_few[0].finding,
        Finding::FastAnswerAfterReturn {
            fast: 4,
            answered: 4
        }
    ));
}

#[test]
fn an_answer_long_after_the_return_or_on_a_later_change_is_not_fast() {
    let page = Page::open("page-a", "device-a")
        .answer(1, 10_000)
        .leave(20_000, 25_000)
        // A change of a question answered before the leave.
        .answer(1, 26_000)
        .leave(30_000, 35_000)
        .answer(2, 37_001);
    assert_eq!(flags(vec![page]), Vec::new());
}

#[test]
fn time_away_is_graded_by_its_total_and_by_its_share() {
    let away = |from_ms: i64, to_ms: i64, end_ms: i64| {
        let page = Page::open("page-a", "device-a")
            .leave(from_ms, to_ms)
            .answer(1, end_ms);
        flags(vec![page])[0].severity
    };
    let minute = 60_000;
    assert_eq!(
        away(minute, 11 * minute + 1, 120 * minute),
        Severity::Strong
    );
    assert_eq!(away(minute, 4 * minute, 10 * minute), Severity::Strong);
    assert_eq!(away(minute, 4 * minute, 60 * minute), Severity::Medium);
    assert_eq!(away(minute, minute + 40_000, 6 * minute), Severity::Medium);
    assert_eq!(away(minute, minute + 40_000, 60 * minute), Severity::Weak);
    assert_eq!(away(minute, minute + 12_000, 60 * minute), Severity::Weak);
    let short = Page::open("page-a", "device-a")
        .leave(minute, minute + 8_000)
        .answer(1, 60 * minute);
    assert_eq!(flags(vec![short]), Vec::new());
}

#[test]
fn another_window_counts_as_away_and_is_shown_apart() {
    let page = Page::open("page-a", "device-a")
        .leave(10_000, 70_000)
        // Another window beside the test, which stays on screen.
        .at(Kind::Blur, 100_000)
        .at(Kind::Focus, 160_000)
        .answer(1, 1_200_000);
    let found = flags(vec![page]);
    assert_eq!(
        found[0].finding,
        Finding::LongTimeAway {
            away_ms: 120_000,
            other_window_ms: 60_002,
            longest_ms: 60_000,
            leaves: 2,
            span_ms: 1_200_000,
        }
    );
    assert_eq!(found[0].severity, Severity::Medium);
}

#[test]
fn a_leave_without_a_return_is_dropped() {
    // The tab was closed while away, and the next page load answered; on
    // another page a leave ended by an answer with no focus seen.
    let closed = Page::open("page-a", "device-a")
        .leave(10_000, 15_000)
        .at(Kind::Hidden, 20_000);
    let answered = Page::open("page-b", "device-a")
        .at(Kind::Blur, 10_000)
        .answer(1, 600_000);
    assert_eq!(flags(vec![closed, answered]), Vec::new());
}

#[test]
fn a_second_browser_is_medium() {
    let found = flags(vec![
        Page::open("page-a", "device-a"),
        Page::open("page-b", "device-a"),
        Page::open("page-c", "device-b"),
    ]);
    assert_eq!(
        found,
        [Flag {
            severity: Severity::Medium,
            finding: Finding::DeviceChanged { devices: 2 },
            events: vec![at("page-a", 0), at("page-c", 0)],
        }]
    );
}

#[test]
fn a_large_refused_paste_is_medium() {
    let page = Page::open("page-a", "device-a")
        .with(Kind::PasteBlocked, 1_000, |event| event.chars = Some(49))
        .with(Kind::PasteBlocked, 2_000, |event| event.chars = Some(300))
        .with(Kind::PasteBlocked, 3_000, |event| event.chars = Some(50));
    let found = flags(vec![page]);
    assert_eq!(
        found,
        [Flag {
            severity: Severity::Medium,
            finding: Finding::LargePasteAttempt {
                attempts: 2,
                largest_chars: 300,
            },
            events: vec![at("page-a", 2), at("page-a", 3)],
        }]
    );
}

/// An insert of `chars` into `item` at `page_ms`, made by a script or not.
fn insert(page: Page, item: i64, page_ms: i64, chars: i32, scripted: bool) -> Page {
    page.with(Kind::Insert, page_ms, |event| {
        event.item_id = Some(item);
        event.chars = Some(chars);
        event.input_type = Some("insertText".to_owned());
        event.scripted = Some(scripted);
    })
}

#[test]
fn text_that_came_without_typing_is_strong_per_item() {
    let page = Page::open("page-a", "device-a");
    let page = insert(page, 7, 1_000, 25, false);
    let page = insert(page, 7, 2_000, 20, false);
    // 45 characters of a 400-character answer: about 11 %, not flagged.
    let page = insert(page, 8, 3_000, 45, false);
    let page = insert(page, 9, 4_000, 1, true);
    let lengths = HashMap::from([(7, 120), (8, 400), (9, 300)]);
    let found = evaluate(&events(vec![page]), &lengths);
    assert_eq!(
        found,
        [
            Flag {
                severity: Severity::Strong,
                finding: Finding::TextAppearedWithoutTyping {
                    item_id: 7,
                    inserted_chars: 45,
                    answer_chars: 120,
                    scripted: 0,
                },
                events: vec![at("page-a", 1), at("page-a", 2)],
            },
            Flag {
                severity: Severity::Strong,
                finding: Finding::TextAppearedWithoutTyping {
                    item_id: 9,
                    inserted_chars: 1,
                    answer_chars: 300,
                    scripted: 1,
                },
                events: vec![at("page-a", 4)],
            },
        ]
    );
}

#[test]
fn flags_come_strongest_first() {
    let page = answers_after_leaves(6, 6).with(Kind::PasteBlocked, 500_000, |event| {
        event.chars = Some(90);
    });
    let found = flags(vec![page, Page::open("page-b", "device-b")]);
    let severities: Vec<Severity> = found.iter().map(|flag| flag.severity).collect();
    let mut sorted = severities.clone();
    sorted.sort_by(|left, right| right.cmp(left));
    assert_eq!(severities, sorted);
    assert_eq!(severities.first(), Some(&Severity::Strong));
    assert_eq!(found.len(), 4, "tab switching, time away, device, paste");
}

/// The events of `pages` with a move, an open, a device's info and
/// paragraphs on screen put after every event (inside leaves too), and a
/// move after each page's last event, a minute later; numbered apart, so
/// the flags' references stay the same.
fn with_views(pages: Vec<Page>) -> Vec<RecordedEvent> {
    let mut seq = 100_000;
    let mut view = |after: &RecordedEvent, kind: Kind, page_ms: i64| {
        seq += 1;
        RecordedEvent {
            kind,
            seq,
            page_ms,
            item_id: (kind == Kind::Open).then_some(1),
            section_id: matches!(kind, Kind::Part | Kind::Para).then_some(2),
            para_from: (kind == Kind::Para).then_some(1),
            para_to: (kind == Kind::Para).then_some(3),
            device: (kind == Kind::DeviceInfo).then(|| "device-z".to_owned()),
            screen_w: (kind == Kind::DeviceInfo).then_some(412),
            screen_h: (kind == Kind::DeviceInfo).then_some(915),
            dpr_pct: (kind == Kind::DeviceInfo).then_some(263),
            ..after.clone()
        }
    };
    let mut mixed = Vec::new();
    for page in pages {
        let count = page.events.len();
        for (index, event) in page.events.into_iter().enumerate() {
            let kinds = [Kind::Part, Kind::Open, Kind::DeviceInfo, Kind::Para];
            let between = kinds.map(|kind| view(&event, kind, event.page_ms));
            let after_end =
                (index + 1 == count).then(|| view(&event, Kind::Part, event.page_ms + 60_000));
            mixed.push(event);
            mixed.extend(between);
            mixed.extend(after_end);
        }
    }
    mixed
}

#[test]
fn moves_opens_paragraphs_and_device_info_change_no_flag() {
    let lengths = HashMap::from([(7, 120), (9, 300)]);
    let cases: Vec<fn() -> Vec<Page>> = vec![
        || vec![answers_after_leaves(6, 6)],
        || vec![answers_after_leaves(12, 3)],
        || vec![answers_after_leaves(13, 3)],
        || {
            vec![
                Page::open("page-a", "device-a")
                    .leave(10_000, 70_000)
                    .at(Kind::Blur, 100_000)
                    .at(Kind::Focus, 160_000)
                    .answer(1, 1_200_000),
            ]
        },
        || {
            vec![
                Page::open("page-a", "device-a")
                    .leave(60_000, 100_000)
                    .answer(1, 360_000),
                Page::open("page-b", "device-b")
                    .at(Kind::Blur, 10_000)
                    .answer(2, 600_000),
            ]
        },
        || {
            let page = Page::open("page-a", "device-a")
                .with(Kind::PasteBlocked, 2_000, |event| event.chars = Some(300));
            vec![insert(insert(page, 7, 3_000, 45, false), 9, 4_000, 1, true)]
        },
    ];
    for (index, case) in cases.into_iter().enumerate() {
        let plain = evaluate(&events(case()), &lengths);
        assert_ne!(plain, Vec::new(), "case {index} flags something");
        assert_eq!(
            evaluate(&with_views(case()), &lengths),
            plain,
            "case {index}"
        );
    }
}

/// The code that grades never uses the integrity module or its table, nor
/// the answers' revision log (step 3.5a), so a flag or a deleted draft
/// cannot change a score.
#[test]
fn nothing_that_grades_reads_integrity() -> Result<(), std::io::Error> {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(source.join("grading"))? {
        files.push(entry?.path());
    }
    for marking in [
        "job.rs",
        "marks.rs",
        "change.rs",
        "scale.rs",
        "writing.rs",
        "to_key.rs",
    ] {
        files.push(source.join("results").join(marking));
    }
    for file in files {
        let text = std::fs::read_to_string(&file)?;
        let reads = [
            "integrity::",
            "integrity_events",
            "answer_revisions",
            "splice::",
        ]
        .iter()
        .find(|name| text.contains(*name));
        assert!(reads.is_none(), "{} reads {reads:?}", file.display());
    }
    Ok(())
}
