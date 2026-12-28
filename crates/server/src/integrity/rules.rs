//! The rules that turn an attempt's recorded events into flags for the
//! teacher (step 3.4b). Pure: the same events and answers give the same
//! flags, tested in `rules_tests.rs`. A flag is a reason for a person to
//! look, with the attempt's own numbers and the events it rests on; it
//! never changes a score. Thresholds come from the old version
//! (`docs/DECISIONS.md`, "Integrity").

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use utoipa::ToSchema;

use super::{events::Kind, presence, read::RecordedEvent};

/// Most events shown as the ground of one flag.
pub(super) const MAX_EVIDENCE: usize = 40;

/// A blocked paste of at least this many characters is flagged.
const LARGE_PASTE_CHARS: i32 = 50;

/// Text inserted without typing into one item is flagged from this many
/// characters …
pub(crate) const INSERTED_MIN_CHARS: i64 = 40;

/// … when it is also at least this share of the final answer, in percent.
const INSERTED_MIN_PERCENT: i64 = 25;

/// How strong a flag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth a glance; often innocent.
    Weak,
    /// Worth a look at the events.
    Medium,
    /// Worth a talk with the student.
    Strong,
}

/// An event a flag rests on: its page load and its number there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct EventRef {
    /// The page load.
    pub page: String,
    /// The event's number on it.
    pub seq: i32,
}

impl EventRef {
    /// The reference of `event`.
    pub(super) fn of(event: &RecordedEvent) -> Self {
        Self {
            page: event.page.clone(),
            seq: event.seq,
        }
    }
}

/// What a rule found, with the attempt's own numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum Finding {
    /// Answers came within 2 s of coming back to the test, again and again.
    SystematicTabSwitching {
        /// Questions first answered within 2 s of a return.
        fast: u32,
        /// Questions answered.
        answered: u32,
        /// Times the student left the test.
        leaves: u32,
    },
    /// Some answer came within 2 s of coming back, not often enough to be
    /// systematic.
    FastAnswerAfterReturn {
        /// Questions first answered within 2 s of a return.
        fast: u32,
        /// Questions answered.
        answered: u32,
    },
    /// Time spent away from the test: another tab or app, or another
    /// window while the test stayed on screen.
    LongTimeAway {
        /// Time away in all, in milliseconds.
        away_ms: i64,
        /// Of it, in another window while the test stayed on screen.
        other_window_ms: i64,
        /// The longest single leave.
        longest_ms: i64,
        /// Times the student left.
        leaves: u32,
        /// Time the test was open, summed over its page loads.
        span_ms: i64,
    },
    /// The test was opened in more than one browser.
    DeviceChanged {
        /// Browsers seen.
        devices: u32,
    },
    /// Large pastes from outside the test were refused.
    LargePasteAttempt {
        /// Refused pastes of 50 characters or more.
        attempts: u32,
        /// The largest of them, in characters.
        largest_chars: i32,
    },
    /// Text came into an answer without typing, or a script typed it.
    TextAppearedWithoutTyping {
        /// The item.
        item_id: i64,
        /// Characters that came without typing.
        inserted_chars: i64,
        /// Characters of the final answer.
        answer_chars: i64,
        /// Inputs made by a script.
        scripted: u32,
    },
}

impl Finding {
    /// The rule's place in the list among flags of one severity.
    const fn rank(&self) -> u8 {
        match self {
            Self::SystematicTabSwitching { .. } => 0,
            Self::TextAppearedWithoutTyping { .. } => 1,
            Self::LongTimeAway { .. } => 2,
            Self::DeviceChanged { .. } => 3,
            Self::LargePasteAttempt { .. } => 4,
            Self::FastAnswerAfterReturn { .. } => 5,
        }
    }
}

/// A flag on an attempt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Flag {
    /// How strong it is.
    pub severity: Severity,
    /// What was found.
    pub finding: Finding,
    /// The events it rests on, at most 40.
    pub events: Vec<EventRef>,
}

impl Flag {
    /// A flag of `severity` for `finding` resting on `events` (cut to
    /// [`MAX_EVIDENCE`]).
    pub(super) fn new(severity: Severity, finding: Finding, mut events: Vec<EventRef>) -> Self {
        events.truncate(MAX_EVIDENCE);
        Self {
            severity,
            finding,
            events,
        }
    }
}

/// The flags of an attempt whose runner pages recorded `events` (page
/// loads in the order they came, each in the page's order) and whose
/// saved answers have `answer_lengths` characters, by item: strongest
/// first.
#[must_use]
pub(super) fn evaluate(events: &[RecordedEvent], answer_lengths: &HashMap<i64, i64>) -> Vec<Flag> {
    let walk = presence::walk(events);
    let mut flags: Vec<Flag> = [
        presence::tab_switching(&walk),
        presence::time_away(&walk),
        device_changed(events),
        large_paste(events),
    ]
    .into_iter()
    .flatten()
    .chain(text_without_typing(events, answer_lengths))
    .collect();
    flags.sort_by(|left, right| {
        (right.severity.cmp(&left.severity)).then(left.finding.rank().cmp(&right.finding.rank()))
    });
    flags
}

/// A second browser's id among the page loads: medium.
fn device_changed(events: &[RecordedEvent]) -> Option<Flag> {
    let mut seen = BTreeSet::new();
    let firsts: Vec<EventRef> = (events.iter())
        .filter(|event| event.kind == Kind::PageLoad)
        .filter(|event| event.device.as_ref().is_some_and(|id| seen.insert(id)))
        .map(EventRef::of)
        .collect();
    let devices = u32::try_from(firsts.len()).unwrap_or(u32::MAX);
    (devices >= 2).then(|| Flag::new(Severity::Medium, Finding::DeviceChanged { devices }, firsts))
}

/// Refused pastes of [`LARGE_PASTE_CHARS`] or more: medium.
fn large_paste(events: &[RecordedEvent]) -> Option<Flag> {
    let large: Vec<&RecordedEvent> = (events.iter())
        .filter(|event| event.kind == Kind::PasteBlocked)
        .filter(|event| event.chars.unwrap_or(0) >= LARGE_PASTE_CHARS)
        .collect();
    let largest_chars = large.iter().filter_map(|event| event.chars).max()?;
    let finding = Finding::LargePasteAttempt {
        attempts: u32::try_from(large.len()).unwrap_or(u32::MAX),
        largest_chars,
    };
    let refs = large.into_iter().map(EventRef::of).collect();
    Some(Flag::new(Severity::Medium, finding, refs))
}

/// The inserts of one item: characters, scripted ones, the events.
#[derive(Default)]
struct Inserts {
    /// Characters inserted.
    chars: i64,
    /// Inserts made by a script.
    scripted: u32,
    /// The insert events.
    refs: Vec<EventRef>,
}

/// Per item: text inserted without typing of [`INSERTED_MIN_CHARS`] or
/// more and [`INSERTED_MIN_PERCENT`] of the final answer, or any input a
/// script made: strong.
fn text_without_typing(events: &[RecordedEvent], answer_lengths: &HashMap<i64, i64>) -> Vec<Flag> {
    let mut by_item: BTreeMap<i64, Inserts> = BTreeMap::new();
    for event in events.iter().filter(|event| event.kind == Kind::Insert) {
        if let Some(item) = event.item_id {
            let inserts = by_item.entry(item).or_default();
            inserts.chars += i64::from(event.chars.unwrap_or(0));
            inserts.scripted += u32::from(event.scripted == Some(true));
            inserts.refs.push(EventRef::of(event));
        }
    }
    (by_item.into_iter())
        .filter_map(|(item_id, inserts)| {
            let answer_chars = answer_lengths.get(&item_id).copied().unwrap_or(0);
            let large = inserts.chars >= INSERTED_MIN_CHARS
                && inserts.chars * 100 >= answer_chars * INSERTED_MIN_PERCENT;
            (large || inserts.scripted > 0).then(|| {
                let finding = Finding::TextAppearedWithoutTyping {
                    item_id,
                    inserted_chars: inserts.chars,
                    answer_chars,
                    scripted: inserts.scripted,
                };
                Flag::new(Severity::Strong, finding, inserts.refs)
            })
        })
        .collect()
}
