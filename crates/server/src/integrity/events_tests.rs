//! Tests of what an event of each kind may carry.

use super::events::{Batch, EventInput, Invalid, Kind, MAX_BATCH, validate};

/// An event of `kind` with nothing optional.
fn bare(kind: Kind) -> EventInput {
    EventInput {
        seq: 0,
        kind,
        page_ms: 1000,
        item_id: None,
        chars: None,
        input_type: None,
        scripted: None,
        device: None,
    }
}

/// A batch of a valid page with `events`.
fn batch(events: Vec<EventInput>) -> Batch {
    Batch {
        page: "page-0001".to_owned(),
        events,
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
        EventInput {
            item_id: Some(7),
            ..bare(Kind::Answer)
        },
        EventInput {
            item_id: Some(7),
            chars: Some(30),
            ..bare(Kind::Paste)
        },
        EventInput {
            chars: Some(300),
            ..bare(Kind::PasteBlocked)
        },
        EventInput {
            item_id: Some(7),
            chars: Some(120),
            input_type: Some("insertReplacementText".to_owned()),
            scripted: Some(false),
            ..bare(Kind::Insert)
        },
    ]
}

#[test]
fn an_event_of_every_kind_with_its_fields_is_taken() {
    assert_eq!(validate(&batch(one_of_each())), Ok(()));
}

#[test]
fn a_kind_without_what_it_needs_is_refused() {
    for kind in [Kind::PageLoad, Kind::Answer, Kind::Paste, Kind::Insert] {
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
