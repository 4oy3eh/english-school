//! The parts a student finished, for `inbox` (group G of `docs/MCP.md`):
//! Claude reviews each part once it is finished, during the test.
//!
//! A part is finished when the student moved to another part (or the
//! review screen) after answering in it, or when the attempt was handed
//! in. It is reviewed when a review of that part is not undone, or a
//! review of the whole attempt came after it was finished.

use std::{collections::HashMap, hash::BuildHasher};

use super::Placed;
use crate::integrity::events::Kind;

/// A part finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    /// The part (section).
    pub section_id: i64,
    /// When it was finished, in milliseconds since the epoch.
    pub at: i64,
}

/// A review not undone: its part (none for the whole attempt) and when.
#[derive(Clone, Copy, Debug)]
pub struct Reviewed {
    /// The part reviewed; none for the whole attempt.
    pub section_id: Option<i64>,
    /// When, in milliseconds since the epoch.
    pub at: i64,
}

/// The parts of an attempt finished, in the order they were finished: its
/// `events` on one clock, the part of each item (`section_of`), and when
/// it was handed in.
#[must_use]
pub fn finished<S: BuildHasher>(
    events: &[Placed],
    section_of: &HashMap<i64, i64, S>,
    handed_in: Option<i64>,
) -> Vec<Finished> {
    let mut answered: Vec<i64> = Vec::new();
    let mut done: Vec<Finished> = Vec::new();
    for event in events {
        match event.kind {
            Kind::Answer => {
                let section = event.item_id.and_then(|item| section_of.get(&item));
                if let Some(&section) = section.filter(|section| !answered.contains(section)) {
                    answered.push(section);
                }
            }
            Kind::Part => {
                for &section in &answered {
                    let moved = event.section_id != Some(section);
                    if moved && !done.iter().any(|part| part.section_id == section) {
                        done.push(Finished {
                            section_id: section,
                            at: event.at,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(at) = handed_in {
        for &section in &answered {
            if !done.iter().any(|part| part.section_id == section) {
                done.push(Finished {
                    section_id: section,
                    at,
                });
            }
        }
    }
    done
}

/// The parts of `done` no review in `reviews` covers.
#[must_use]
pub fn unreviewed(done: &[Finished], reviews: &[Reviewed]) -> Vec<Finished> {
    (done.iter().copied())
        .filter(|part| {
            !reviews.iter().any(|review| match review.section_id {
                Some(section) => section == part.section_id,
                None => review.at >= part.at,
            })
        })
        .collect()
}
