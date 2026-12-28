//! `away`: each time the student left the test, how long, the part before
//! and on return, and what came in the minute after (`report_away` of
//! `review.py`). The strongest sign in the school's data is a return
//! followed within seconds by a refused paste, or by a run of right answers
//! after a long absence.

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Placed, Screen,
    clock::{clock_field, screen_at},
    seconds, tenth,
};
use crate::integrity::events::Kind;

/// A return by a page load sooner than this after the leave is a reload,
/// not an absence: left out.
const RELOAD_MS: i64 = 10_000;

/// What came after a return is looked at for this long.
const AFTER_MS: i64 = 60_000;

/// The part a page shows right after a reload or a return comes within
/// this (`SETTLE` of `review.py`).
pub const SETTLE_MS: i64 = 1_000;

/// One leave.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Leave {
    /// When it began, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// `hidden` (another tab or app) or `blur` (another window).
    pub kind: Kind,
    /// Seconds away; none when the student never came back on that page.
    pub away_s: Option<f64>,
    /// The part on screen before it.
    pub part_before: String,
    /// The part on screen a second after the return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_after: Option<String>,
    /// The question last answered before it; none before any answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_answered: Option<String>,
    /// Answer events in the 60 s after the return.
    pub answers_next_60s: u32,
    /// Pastes, refused pastes and inserts in the 60 s after the return.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text_next_60s: Vec<TextIn>,
}

/// Text that came into an answer after a return.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TextIn {
    /// Seconds after the return.
    pub after_s: f64,
    /// `paste`, `paste_blocked` or `insert`.
    pub kind: Kind,
    /// Its characters.
    pub chars: Option<i32>,
    /// A refused paste: the text the student tried to paste, its first
    /// 4000 code points; fenced as a student's text by `behaviour_timeline`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused_text: Option<String>,
}

/// The kind that ends a leave of `kind`.
const fn back_kind(kind: Kind) -> Option<Kind> {
    match kind {
        Kind::Hidden => Some(Kind::Visible),
        Kind::Blur => Some(Kind::Focus),
        _ => None,
    }
}

/// The event that ends the leave at `index`, of kind `back`: its return or
/// a page load (a reload closed the page, which never sends its return).
#[must_use]
pub fn return_of(events: &[Placed], index: usize, back: Kind) -> Option<&Placed> {
    (events.iter().skip(index + 1)).find(|event| event.kind == back || event.kind == Kind::PageLoad)
}

/// Every leave of the attempt reviewed; with `part`, only those from or
/// back to that part.
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Vec<Leave> {
    let events = data.events(data.attempt);
    let mut leaves = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let Some(back_kind) = back_kind(event.kind) else {
            continue;
        };
        let back = return_of(events, index, back_kind);
        if back.is_some_and(|back| back.kind == Kind::PageLoad && back.at - event.at < RELOAD_MS) {
            continue;
        }
        let before = screen_at(events, event.at);
        let after = back.map(|back| screen_at(events, back.at + SETTLE_MS));
        let wanted = |screen: Screen| part.is_none_or(|part| screen == Screen::Part(part));
        if !wanted(before) && !after.is_some_and(wanted) {
            continue;
        }
        let last = (events.iter().take(index).rev())
            .find(|earlier| earlier.kind == Kind::Answer)
            .and_then(|answer| answer.item_id);
        let mut leave = Leave {
            at: event.at,
            kind: event.kind,
            away_s: back.map(|back| tenth(seconds(back.at - event.at))),
            part_before: data.screen_name(before),
            part_after: after.map(|screen| data.screen_name(screen)),
            last_answered: last.map(|item| data.question_name(item)),
            answers_next_60s: 0,
            text_next_60s: Vec::new(),
        };
        if let Some(back) = back {
            next_minute(events, back.at, &mut leave);
        }
        leaves.push(leave);
    }
    leaves
}

/// Fills what came in the minute after a return at `back`.
fn next_minute(events: &[Placed], back: i64, leave: &mut Leave) {
    let after = (events.iter()).filter(|event| back <= event.at && event.at <= back + AFTER_MS);
    for event in after {
        match event.kind {
            Kind::Answer => leave.answers_next_60s += 1,
            Kind::Paste | Kind::PasteBlocked | Kind::Insert => leave.text_next_60s.push(TextIn {
                after_s: tenth(seconds(event.at - back)),
                kind: event.kind,
                chars: event.chars,
                refused_text: event.refused_text.clone(),
            }),
            _ => {}
        }
    }
}
