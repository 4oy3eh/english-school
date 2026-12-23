//! Tests of the statistics of the teacher's marks.

use super::{
    prompt::Length,
    stats::{LengthStats, Reason, ReasonCount, Reviewed, TypeStats, median, stats},
};

/// A marked draft.
fn reviewed(
    length: Length,
    item_type: &str,
    reason: Option<Reason>,
    words: (usize, Option<usize>),
) -> Reviewed {
    Reviewed {
        length,
        item_type: item_type.to_owned(),
        satisfied: reason.is_none(),
        reason,
        draft_words: words.0,
        approved_words: words.1,
    }
}

#[test]
fn the_median_of_an_even_count_is_the_mean_of_the_middle_two() {
    assert_eq!(median(&mut []), None);
    assert_eq!(median(&mut [7]), Some(7.0));
    assert_eq!(median(&mut [30, 10, 20]), Some(20.0));
    assert_eq!(median(&mut [40, 10, 30, 20]), Some(25.0));
}

#[test]
fn no_marks_count_zero_everywhere() {
    let empty = stats(&[]);
    assert_eq!((empty.reviewed, empty.satisfied), (0, 0));
    assert_eq!(empty.types, []);
    assert_eq!(empty.lengths.len(), 2);
    assert!((empty.lengths.iter()).all(|each| each.reviewed == 0 && each.draft_words.is_none()));
    assert!(empty.reasons.iter().all(|each| each.count == 0));
    assert_eq!(empty.reasons.len(), Reason::ALL.len());
}

/// Four marked drafts: one satisfied short choice, a short gap fill too
/// short, a full choice too long and a full choice that needs none.
fn four() -> [Reviewed; 4] {
    [
        reviewed(Length::Short, "single_choice", None, (30, Some(30))),
        reviewed(
            Length::Short,
            "gap_fill",
            Some(Reason::TooShort),
            (20, Some(45)),
        ),
        reviewed(
            Length::Full,
            "single_choice",
            Some(Reason::TooLong),
            (90, Some(50)),
        ),
        reviewed(
            Length::Full,
            "single_choice",
            Some(Reason::NotNeeded),
            (80, None),
        ),
    ]
}

#[test]
fn marks_count_per_length_with_the_median_words() {
    let counted = stats(&four());
    assert_eq!((counted.reviewed, counted.satisfied), (4, 1));
    assert_eq!(
        counted.lengths,
        vec![
            LengthStats {
                length: Length::Short,
                reviewed: 2,
                satisfied: 1,
                draft_words: Some(25.0),
                approved_words: Some(37.5),
            },
            LengthStats {
                length: Length::Full,
                reviewed: 2,
                satisfied: 0,
                draft_words: Some(85.0),
                approved_words: Some(50.0),
            },
        ]
    );
}

#[test]
fn marks_count_per_item_type_and_reason() {
    let counted = stats(&four());
    assert_eq!(
        counted.types,
        vec![
            TypeStats {
                item_type: "gap_fill".to_owned(),
                reviewed: 1,
                satisfied: 0
            },
            TypeStats {
                item_type: "single_choice".to_owned(),
                reviewed: 3,
                satisfied: 1
            },
        ]
    );
    let given: Vec<ReasonCount> = (counted.reasons.into_iter())
        .filter(|each| each.count > 0)
        .collect();
    assert_eq!(
        given,
        vec![
            ReasonCount {
                reason: Reason::TooLong,
                count: 1
            },
            ReasonCount {
                reason: Reason::TooShort,
                count: 1
            },
            ReasonCount {
                reason: Reason::NotNeeded,
                count: 1
            },
        ]
    );
}
