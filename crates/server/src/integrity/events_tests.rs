//! Tests of what an event of each kind may carry.

use super::events::{
    Batch, EventInput, InputStats, Invalid, Kind, MAX_BATCH, MAX_REFUSED_TEXT,
    MAX_VIEWS_PER_ATTEMPT, validate, within_view_budget,
};

/// An event of `kind` with nothing optional.
fn bare(kind: Kind) -> EventInput {
    EventInput {
        seq: 0,
        kind,
        page_ms: 1000,
        item_id: None,
        chars: None,
        refused_text: None,
        input_type: None,
        scripted: None,
        device: None,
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
    }
}

/// A `translated` into `lang` seen by `signs`.
fn translated(lang: Option<&str>, signs: &str) -> EventInput {
    EventInput {
        translated_to: lang.map(str::to_owned),
        detected_by: Some(signs.to_owned()),
        ..bare(Kind::Translated)
    }
}

/// A `para` of paragraphs `from` to `to` of part 3.
fn para(from: i16, to: i16) -> EventInput {
    EventInput {
        section_id: Some(3),
        para_from: Some(from),
        para_to: Some(to),
        ..bare(Kind::Para)
    }
}

/// A `device_info` of a phone's screen, without a model.
fn device_info() -> EventInput {
    EventInput {
        device: Some("device-01".to_owned()),
        screen_w: Some(412),
        screen_h: Some(915),
        dpr_pct: Some(263),
        ..bare(Kind::DeviceInfo)
    }
}

/// A refused paste of `text` into item 7.
fn refused(text: &str) -> EventInput {
    EventInput {
        item_id: Some(7),
        chars: i32::try_from(text.encode_utf16().count()).ok(),
        refused_text: Some(text.to_owned()),
        ..bare(Kind::PasteBlocked)
    }
}

/// A batch of a valid page with `events`.
fn batch(events: Vec<EventInput>) -> Batch {
    Batch {
        page: "page-0001".to_owned(),
        events,
    }
}

/// A bare event of `kind` on item 7.
fn on_item(kind: Kind) -> EventInput {
    EventInput {
        item_id: Some(7),
        ..bare(kind)
    }
}

/// An event of every kind, each with what its kind needs.
fn one_of_each() -> Vec<EventInput> {
    vec![
        EventInput {
            device: Some("device-01".to_owned()),
            ..bare(Kind::PageLoad)
        },
        bare(Kind::Hidden),
        bare(Kind::Visible),
        bare(Kind::Blur),
        bare(Kind::Focus),
        on_item(Kind::Answer),
        EventInput {
            item_id: Some(7),
            chars: Some(30),
            ..bare(Kind::Paste)
        },
        EventInput {
            chars: Some(300),
            ..bare(Kind::PasteBlocked)
        },
        refused("The answer is B"),
        EventInput {
            item_id: Some(7),
            chars: Some(120),
            input_type: Some("insertReplacementText".to_owned()),
            scripted: Some(false),
            ..bare(Kind::Insert)
        },
        EventInput {
            section_id: Some(3),
            ..bare(Kind::Part)
        },
        // The review screen.
        bare(Kind::Part),
        on_item(Kind::Open),
        device_info(),
        EventInput {
            model: Some("Pixel 7".to_owned()),
            ..device_info()
        },
        para(2, 4),
        para(0, 0),
        input_stats(STATS),
        translated(Some("ru"), "class,lang"),
        translated(None, "sentinel"),
        bare(Kind::Untranslated),
    ]
}

#[test]
fn an_event_of_every_kind_with_its_fields_is_taken() {
    assert_eq!(validate(&batch(one_of_each())), Ok(()));
}

#[test]
fn a_keyboards_own_text_is_a_paste_with_its_input_type() {
    let own = EventInput {
        item_id: Some(7),
        chars: Some(15),
        input_type: Some("insertText".to_owned()),
        scripted: Some(false),
        ..bare(Kind::Paste)
    };
    assert_eq!(validate(&batch(vec![own])), Ok(()));
}

#[test]
fn a_kind_without_what_it_needs_is_refused() {
    for kind in [
        Kind::PageLoad,
        Kind::Answer,
        Kind::Paste,
        Kind::Insert,
        Kind::Open,
        Kind::DeviceInfo,
        Kind::Para,
        Kind::InputStats,
        Kind::Translated,
    ] {
        assert_eq!(
            validate(&batch(vec![bare(kind)])),
            Err(Invalid::Event(0)),
            "{kind:?}"
        );
    }
}

#[test]
fn a_field_of_another_kind_is_refused() {
    let wrong = [
        EventInput {
            item_id: Some(7),
            ..bare(Kind::Hidden)
        },
        EventInput {
            chars: Some(5),
            item_id: Some(7),
            ..bare(Kind::Answer)
        },
        EventInput {
            device: Some("device-01".to_owned()),
            ..bare(Kind::Blur)
        },
        EventInput {
            section_id: Some(3),
            chars: Some(5),
            ..bare(Kind::Paste)
        },
        EventInput {
            input_type: Some("insertText".to_owned()),
            chars: Some(5),
            ..bare(Kind::Paste)
        },
    ];
    for event in wrong {
        let kind = event.kind;
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "{kind:?}"
        );
    }
}

#[test]
fn numbers_out_of_range_are_refused() {
    let mut events = one_of_each();
    if let Some(first) = events.first_mut() {
        first.seq = -1;
    }
    assert_eq!(validate(&batch(events)), Err(Invalid::Event(0)));
    let late = EventInput {
        page_ms: 49 * 60 * 60 * 1000,
        ..bare(Kind::Hidden)
    };
    assert_eq!(validate(&batch(vec![late])), Err(Invalid::Event(0)));
    let negative = EventInput {
        chars: Some(-1),
        ..bare(Kind::PasteBlocked)
    };
    assert_eq!(validate(&batch(vec![negative])), Err(Invalid::Event(0)));
}

#[test]
fn ids_are_letters_digits_and_dashes() {
    let mut bad_page = batch(vec![bare(Kind::Hidden)]);
    bad_page.page = "short".to_owned();
    assert_eq!(validate(&bad_page), Err(Invalid::Page));
    bad_page.page = "page with spaces".to_owned();
    assert_eq!(validate(&bad_page), Err(Invalid::Page));
    let bad_device = EventInput {
        device: Some("<script>".to_owned()),
        ..bare(Kind::PageLoad)
    };
    assert_eq!(validate(&batch(vec![bad_device])), Err(Invalid::Event(0)));
}

#[test]
fn a_batch_holds_one_to_two_hundred_events() {
    assert_eq!(validate(&batch(Vec::new())), Err(Invalid::Size));
    let full: Vec<_> = (0..MAX_BATCH).map(|_| bare(Kind::Blur)).collect();
    assert_eq!(validate(&batch(full)), Ok(()));
    let over: Vec<_> = (0..=MAX_BATCH).map(|_| bare(Kind::Blur)).collect();
    assert_eq!(validate(&batch(over)), Err(Invalid::Size));
}

#[test]
fn a_device_info_holds_its_screen_and_model_in_range() {
    let wrong = [
        EventInput {
            screen_h: None,
            ..device_info()
        },
        EventInput {
            screen_w: Some(0),
            ..device_info()
        },
        EventInput {
            screen_h: Some(10_001),
            ..device_info()
        },
        EventInput {
            dpr_pct: Some(49),
            ..device_info()
        },
        EventInput {
            dpr_pct: Some(801),
            ..device_info()
        },
        EventInput {
            model: Some(String::new()),
            ..device_info()
        },
        EventInput {
            model: Some("ж".repeat(65)),
            ..device_info()
        },
    ];
    for (index, event) in wrong.into_iter().enumerate() {
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "case {index}"
        );
    }
    let longest = EventInput {
        model: Some("ж".repeat(64)),
        screen_w: Some(10_000),
        screen_h: Some(1),
        dpr_pct: Some(800),
        ..device_info()
    };
    assert_eq!(validate(&batch(vec![longest])), Ok(()));
}

/// The kinds of `events`.
fn kinds(events: &[&EventInput]) -> Vec<Kind> {
    events.iter().map(|event| event.kind).collect()
}

#[test]
fn view_events_past_their_budget_are_skipped_and_the_rest_kept() {
    let events = vec![
        bare(Kind::Part),
        bare(Kind::Hidden),
        EventInput {
            item_id: Some(7),
            ..bare(Kind::Open)
        },
        bare(Kind::Visible),
        device_info(),
        para(1, 2),
    ];
    assert_eq!(kinds(&within_view_budget(&events, 0)).len(), 6);
    assert_eq!(
        kinds(&within_view_budget(&events, MAX_VIEWS_PER_ATTEMPT - 1)),
        [Kind::Part, Kind::Hidden, Kind::Visible, Kind::DeviceInfo]
    );
    assert_eq!(
        kinds(&within_view_budget(&events, MAX_VIEWS_PER_ATTEMPT - 3)),
        [
            Kind::Part,
            Kind::Hidden,
            Kind::Open,
            Kind::Visible,
            Kind::DeviceInfo,
            Kind::Para
        ]
    );
    assert_eq!(
        kinds(&within_view_budget(&events, MAX_VIEWS_PER_ATTEMPT + 5)),
        [Kind::Hidden, Kind::Visible, Kind::DeviceInfo]
    );
}

#[test]
fn a_part_or_device_field_of_another_kind_is_refused() {
    let wrong = [
        EventInput {
            section_id: Some(3),
            item_id: Some(7),
            ..bare(Kind::Open)
        },
        EventInput {
            item_id: Some(7),
            ..bare(Kind::Part)
        },
        EventInput {
            screen_w: Some(412),
            screen_h: Some(915),
            dpr_pct: Some(263),
            device: Some("device-01".to_owned()),
            ..bare(Kind::PageLoad)
        },
        EventInput {
            model: Some("Pixel 7".to_owned()),
            device: Some("device-01".to_owned()),
            ..bare(Kind::DeviceInfo)
        },
        EventInput {
            section_id: Some(3),
            ..device_info()
        },
    ];
    for event in wrong {
        let kind = event.kind;
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "{kind:?}"
        );
    }
}

#[test]
fn a_para_holds_its_part_and_paragraphs_in_order_and_range() {
    let wrong = [
        // No part.
        EventInput {
            section_id: None,
            ..para(1, 2)
        },
        // Only one end.
        EventInput {
            para_to: None,
            ..para(1, 2)
        },
        EventInput {
            para_from: None,
            ..para(1, 2)
        },
        // The first after the last.
        para(3, 2),
        // Out of range.
        para(-1, 2),
        para(0, 1000),
        // A field of another kind.
        EventInput {
            item_id: Some(7),
            ..para(1, 2)
        },
    ];
    for (index, event) in wrong.into_iter().enumerate() {
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "case {index}"
        );
    }
    assert_eq!(validate(&batch(vec![para(0, 999), para(999, 999)])), Ok(()));
    // Paragraphs on another kind.
    let on_part = EventInput {
        section_id: Some(3),
        para_from: Some(1),
        para_to: Some(2),
        ..bare(Kind::Part)
    };
    assert_eq!(validate(&batch(vec![on_part])), Err(Invalid::Event(0)));
}

#[test]
fn a_refused_paste_holds_its_text_up_to_the_cap() {
    // Code points are counted, not bytes: 4000 Cyrillic letters fit.
    let full = "я".repeat(MAX_REFUSED_TEXT);
    assert_eq!(validate(&batch(vec![refused(&full)])), Ok(()));
    let over = "a".repeat(MAX_REFUSED_TEXT + 1);
    assert_eq!(
        validate(&batch(vec![refused(&over)])),
        Err(Invalid::Event(0))
    );
    for bad in ["", "an answer\0 with NUL"] {
        assert_eq!(
            validate(&batch(vec![refused(bad)])),
            Err(Invalid::Event(0)),
            "{bad:?}"
        );
    }
}

#[test]
fn only_a_refused_paste_carries_a_text() {
    for kind in [Kind::Paste, Kind::Insert] {
        let event = EventInput {
            kind,
            input_type: (kind == Kind::Insert).then(|| "insertText".to_owned()),
            scripted: (kind == Kind::Insert).then_some(false),
            ..refused("copied text")
        };
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "{kind:?}"
        );
    }
}

/// Counts of a Writing text typed on a phone: letters, two suggested words
/// of 9 characters, a dictated phrase of 40 and an autocorrected word.
const STATS: InputStats = InputStats {
    typed: 300,
    words: 2,
    word_chars: 18,
    phrases: 1,
    phrase_chars: 40,
    replaced: 1,
    replaced_chars: 4,
};

/// An `input_stats` of item 7 with `stats`.
fn input_stats(stats: InputStats) -> EventInput {
    EventInput {
        item_id: Some(7),
        input_stats: Some(stats),
        ..bare(Kind::InputStats)
    }
}

#[test]
fn input_stats_hold_an_item_and_possible_counts() {
    assert_eq!(validate(&batch(vec![input_stats(STATS)])), Ok(()));
    let one_letter = InputStats {
        typed: 1,
        words: 0,
        word_chars: 0,
        phrases: 0,
        phrase_chars: 0,
        replaced: 0,
        replaced_chars: 0,
    };
    assert_eq!(validate(&batch(vec![input_stats(one_letter)])), Ok(()));
    let wrong = [
        // Nothing arrived.
        InputStats {
            typed: 0,
            ..one_letter
        },
        InputStats { typed: -1, ..STATS },
        InputStats {
            typed: 1_000_001,
            ..STATS
        },
        // Two words cannot add 1 or 23 characters.
        InputStats {
            word_chars: 1,
            ..STATS
        },
        InputStats {
            word_chars: 23,
            ..STATS
        },
        // A phrase adds 12 characters or more.
        InputStats {
            phrase_chars: 11,
            ..STATS
        },
        // Characters without an input.
        InputStats {
            phrases: 0,
            phrase_chars: 0,
            replaced: 0,
            ..STATS
        },
    ];
    for (index, stats) in wrong.into_iter().enumerate() {
        assert_eq!(
            validate(&batch(vec![input_stats(stats)])),
            Err(Invalid::Event(0)),
            "case {index}"
        );
    }
}

#[test]
fn input_stats_need_their_item_and_no_other_kind_has_them() {
    let no_item = EventInput {
        item_id: None,
        ..input_stats(STATS)
    };
    let no_stats = EventInput {
        input_stats: None,
        ..input_stats(STATS)
    };
    let on_answer = EventInput {
        kind: Kind::Answer,
        ..input_stats(STATS)
    };
    for (index, event) in [no_item, no_stats, on_answer].into_iter().enumerate() {
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "case {index}"
        );
    }
}

#[test]
fn input_stats_keep_their_order_in_the_database() {
    assert_eq!(InputStats::from_slice(&STATS.to_array()), Some(STATS));
    assert_eq!(InputStats::from_slice(&[1, 2, 3]), None);
}

#[test]
fn a_refused_keyboard_text_says_its_input_type() {
    let keyboard = EventInput {
        input_type: Some("insertText".to_owned()),
        scripted: Some(false),
        ..refused("A ready sentence from the clipboard.")
    };
    assert_eq!(validate(&batch(vec![keyboard])), Ok(()));
    let half = EventInput {
        input_type: Some("insertText".to_owned()),
        ..refused("A ready sentence from the clipboard.")
    };
    assert_eq!(validate(&batch(vec![half])), Err(Invalid::Event(0)));
}

#[test]
fn a_translation_names_known_signs_once_and_a_language_tag() {
    let wrong = [
        translated(Some("ru"), ""),
        translated(Some("ru"), "camera"),
        translated(Some("ru"), "class,class"),
        translated(Some("ru"), "class,"),
        translated(Some(""), "class"),
        translated(Some("ru RU"), "class"),
        translated(Some(&"a".repeat(36)), "class"),
        // A language without signs.
        EventInput {
            translated_to: Some("ru".to_owned()),
            ..bare(Kind::Translated)
        },
        // Translation fields on another kind.
        EventInput {
            detected_by: Some("class".to_owned()),
            ..bare(Kind::Untranslated)
        },
        EventInput {
            translated_to: Some("ru".to_owned()),
            ..bare(Kind::Hidden)
        },
        EventInput {
            item_id: Some(7),
            ..translated(None, "font")
        },
    ];
    for (index, event) in wrong.into_iter().enumerate() {
        assert_eq!(
            validate(&batch(vec![event])),
            Err(Invalid::Event(0)),
            "case {index}"
        );
    }
    let every = translated(Some("zh-Hant-TW"), "class,lang,font,sentinel");
    assert_eq!(validate(&batch(vec![every])), Ok(()));
}
