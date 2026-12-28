//! Leaving the test and coming back: the walk over an attempt's page loads
//! that finds every leave and every question's first answer, and the two
//! rules built on it (answers right after a return, time away).
//!
//! The student is away while the page is hidden (another tab or app) or
//! the window has lost focus with the page on screen (another window, owner
//! 2026-12-23). A leave ends when both are back. Times come from each
//! page's own clock; a leave still open when its page ends (the tab was
//! closed) is dropped, and so is one an answer ends without a return: when
//! in doubt, no flag.

use std::collections::HashSet;

use super::{
    events::Kind,
    read::RecordedEvent,
    rules::{EventRef, Finding, Flag, MAX_EVIDENCE, Severity},
};

/// An answer within this many milliseconds of a return counts as fast.
const FAST_AFTER_RETURN_MS: i64 = 2_000;

/// Questions answered before answers after returns can be systematic …
const SYSTEMATIC_MIN_ANSWERED: u32 = 5;

/// … and fast answers needed.
const SYSTEMATIC_MIN_FAST: u32 = 3;

/// Time away that is strong whatever the share: 10 minutes.
const AWAY_STRONG_MS: i64 = 10 * 60 * 1000;

/// Time away that is medium whatever the share, and the least for a
/// strong share: 2 minutes.
const AWAY_MEDIUM_MS: i64 = 2 * 60 * 1000;

/// Time away that is weak, and the least for a medium share: 30 seconds.
const AWAY_WEAK_MS: i64 = 30 * 1000;

/// One leave that is weak by itself: 10 seconds.
const AWAY_SINGLE_MS: i64 = 10 * 1000;

/// A leave: the event it began with, the one it ended with, how long.
pub(super) struct Leave {
    /// The event that began it.
    from: EventRef,
    /// The event that ended it.
    to: EventRef,
    /// How long, in milliseconds.
    ms: i64,
    /// Of it, with the page on screen (another window).
    other_window_ms: i64,
}

/// A question's first answer and, when it came right after a return, the
/// leave before it.
pub(super) struct FirstAnswer {
    /// The answer event.
    at: EventRef,
    /// Milliseconds since the return, with the leave, when the student had
    /// come back and not left again before answering.
    after_return: Option<(i64, usize)>,
}

/// What the walk found.
#[derive(Default)]
pub(super) struct Walk {
    /// Every leave that ended with a return.
    leaves: Vec<Leave>,
    /// Every question's first answer, in order.
    answers: Vec<FirstAnswer>,
    /// Time the test was open, summed over its page loads.
    span_ms: i64,
}

/// A leave not yet ended.
struct Open {
    /// The event that began it.
    from: EventRef,
    /// When it began.
    start_ms: i64,
    /// Time so far with the page on screen.
    other_window_ms: i64,
    /// When the last event came during it.
    last_ms: i64,
}

/// The state of the walk over one page load.
#[derive(Default)]
struct Page {
    /// The page is hidden.
    hidden: bool,
    /// The window has lost focus.
    blurred: bool,
    /// The leave under way.
    open: Option<Open>,
    /// The index of the last leave of this page and when it ended, until
    /// the student leaves again.
    returned: Option<(usize, i64)>,
}

/// Walks the page loads of `events` (each page's events together, in its
/// order). Kinds no rule reads (moves, opens, a device's info) are left
/// out, so they change neither a leave nor the time the test was open.
pub(super) fn walk(events: &[RecordedEvent]) -> Walk {
    let mut walk = Walk::default();
    let mut answered = HashSet::new();
    let read: Vec<&RecordedEvent> = (events.iter())
        .filter(|event| event.kind.for_rules())
        .collect();
    for page in read.chunk_by(|left, right| left.page == right.page) {
        let mut state = Page::default();
        for &event in page {
            state.step(event, &mut walk);
            if let (Kind::Answer, Some(item)) = (event.kind, event.item_id)
                && answered.insert(item)
            {
                let after_return = (state.returned)
                    .map(|(index, returned_ms)| (event.page_ms - returned_ms, index));
                walk.answers.push(FirstAnswer {
                    at: EventRef::of(event),
                    after_return,
                });
            }
        }
        if let (Some(first), Some(last)) = (page.first(), page.last()) {
            walk.span_ms += last.page_ms - first.page_ms;
        }
    }
    walk
}

impl Page {
    /// Takes `event` into the state; a leave that ends goes to `walk`.
    fn step(&mut self, event: &RecordedEvent, walk: &mut Walk) {
        if let Some(open) = &mut self.open {
            if !self.hidden {
                open.other_window_ms += event.page_ms - open.last_ms;
            }
            open.last_ms = event.page_ms;
        }
        match event.kind {
            Kind::Hidden => self.hidden = true,
            Kind::Visible => self.hidden = false,
            Kind::Blur => self.blurred = true,
            Kind::Focus => self.blurred = false,
            // An answer means the student is on the page: a leave it ends
            // had no seen return and is dropped.
            Kind::Answer if self.open.is_some() => {
                *self = Self::default();
                return;
            }
            Kind::PageLoad
            | Kind::Answer
            | Kind::Paste
            | Kind::PasteBlocked
            | Kind::Insert
            | Kind::Part
            | Kind::Open
            | Kind::DeviceInfo
            | Kind::Para
            | Kind::InputStats
            | Kind::Translated
            | Kind::Untranslated => {}
        }
        let away = self.hidden || self.blurred;
        if away && self.open.is_none() {
            self.open = Some(Open {
                from: EventRef::of(event),
                start_ms: event.page_ms,
                other_window_ms: 0,
                last_ms: event.page_ms,
            });
            self.returned = None;
        } else if !away && let Some(open) = self.open.take() {
            walk.leaves.push(Leave {
                from: open.from,
                to: EventRef::of(event),
                ms: event.page_ms - open.start_ms,
                other_window_ms: open.other_window_ms,
            });
            self.returned = Some((walk.leaves.len() - 1, event.page_ms));
        }
    }
}

/// The count of `items` as a `u32`.
fn count<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}

/// Answers within 2 s of a return: systematic (strong at half the answers,
/// medium at a quarter, with at least 5 answered and 3 fast), else weak
/// from one.
pub(super) fn tab_switching(walk: &Walk) -> Option<Flag> {
    let fast: Vec<&FirstAnswer> = (walk.answers.iter())
        .filter(|answer| {
            answer
                .after_return
                .is_some_and(|(ms, _)| ms <= FAST_AFTER_RETURN_MS)
        })
        .collect();
    let refs: Vec<EventRef> = (fast.iter())
        .flat_map(|answer| {
            let leave = answer
                .after_return
                .and_then(|(_, index)| walk.leaves.get(index));
            let around = leave.map(|leave| [leave.from.clone(), leave.to.clone()]);
            around.into_iter().flatten().chain([answer.at.clone()])
        })
        .collect();
    let (fast, answered) = (count(&fast), count(&walk.answers));
    let systematic = answered >= SYSTEMATIC_MIN_ANSWERED && fast >= SYSTEMATIC_MIN_FAST;
    let severity = if systematic && fast * 2 >= answered {
        Severity::Strong
    } else if systematic && fast * 4 >= answered {
        Severity::Medium
    } else if fast >= 1 {
        let finding = Finding::FastAnswerAfterReturn { fast, answered };
        return Some(Flag::new(Severity::Weak, finding, refs));
    } else {
        return None;
    };
    let leaves = count(&walk.leaves);
    let finding = Finding::SystematicTabSwitching {
        fast,
        answered,
        leaves,
    };
    Some(Flag::new(severity, finding, refs))
}

/// Time away, by the total and by its share of the time the test was
/// open.
pub(super) fn time_away(walk: &Walk) -> Option<Flag> {
    let away_ms: i64 = walk.leaves.iter().map(|leave| leave.ms).sum();
    let longest_ms = walk.leaves.iter().map(|leave| leave.ms).max()?;
    let span_ms = walk.span_ms;
    // The share of the time open, compared without division.
    let share_at_least = |percent: i64| span_ms > 0 && away_ms * 100 >= span_ms * percent;
    let severity = if away_ms >= AWAY_STRONG_MS || (share_at_least(30) && away_ms >= AWAY_MEDIUM_MS)
    {
        Severity::Strong
    } else if away_ms >= AWAY_MEDIUM_MS || (share_at_least(10) && away_ms >= AWAY_WEAK_MS) {
        Severity::Medium
    } else if away_ms >= AWAY_WEAK_MS || longest_ms >= AWAY_SINGLE_MS {
        Severity::Weak
    } else {
        return None;
    };
    let finding = Finding::LongTimeAway {
        away_ms,
        other_window_ms: walk.leaves.iter().map(|leave| leave.other_window_ms).sum(),
        longest_ms,
        leaves: count(&walk.leaves),
        span_ms,
    };
    let refs = (walk.leaves.iter())
        .take(MAX_EVIDENCE / 2)
        .flat_map(|leave| [leave.from.clone(), leave.to.clone()])
        .collect();
    Some(Flag::new(severity, finding, refs))
}
