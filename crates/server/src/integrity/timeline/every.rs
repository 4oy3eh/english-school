//! `timeline`: every event of the attempt reviewed with the gap since the
//! one before, the part on screen and what it concerns, an answer given
//! while the page was translated marked (`report_timeline` of
//! `review.py`).

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Screen,
    clock::clock_field,
    seconds, tenth,
    translated::answered_while_translated,
    window::{MAX_EVENTS, describe, is_zero},
};
use crate::integrity::events::Kind;

/// The events.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Timeline {
    /// Each event, at most 200: narrow with `part`, read on with `skip`,
    /// or read a span with the window `from`–`to`.
    pub events: Vec<Line>,
    /// Events left out by `skip`.
    #[serde(skip_serializing_if = "is_zero")]
    pub skipped: usize,
    /// Events past the 200 listed: read them with `skip`.
    pub more_events: usize,
}

/// One event.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Line {
    /// When, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// Seconds since the attempt's event before it.
    pub gap_s: f64,
    /// What happened.
    pub kind: Kind,
    /// What was on screen: a part's title, `review`, `loading` (a page
    /// load before its first move) or `unknown`.
    pub on_screen: String,
    /// What it concerns: the question with its characters, the browser of
    /// a page load, the screen of a device, the paragraphs, the keyboard's
    /// counts, the part moved to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    /// A refused paste: the text the student tried to paste; fenced by
    /// `behaviour_timeline`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused_text: Option<String>,
    /// An answer given while the page was translated: annulled since the
    /// app blocks translation (2026-12-28).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub translated: bool,
}

/// Every event of the attempt reviewed; with `part`, those while it was on
/// screen and those of its questions; the first `skip` left out.
#[must_use]
pub fn report(data: &Data, part: Option<i64>, skip: usize) -> Timeline {
    let events = data.events(data.attempt);
    let marked = answered_while_translated(events);
    let in_part = |item: Option<i64>| {
        item.is_some_and(|item| {
            (data.items.get(&item)).is_some_and(|found| Some(found.section_id) == part)
        })
    };
    let mut shown = Screen::Unknown;
    let mut before: Option<i64> = None;
    let mut lines = Vec::new();
    let mut skipped = 0;
    let mut more_events = 0;
    for (event, translated) in events.iter().zip(marked) {
        let gap = before.map_or(0.0, |before| seconds(event.at - before));
        before = Some(event.at);
        match event.kind {
            Kind::Part => shown = event.section_id.map_or(Screen::Review, Screen::Part),
            Kind::PageLoad => shown = Screen::Loading,
            _ => {}
        }
        let wanted = part.is_none_or(|part| shown == Screen::Part(part) || in_part(event.item_id));
        if !wanted {
            continue;
        }
        if skipped < skip {
            skipped += 1;
            continue;
        }
        if lines.len() == MAX_EVENTS {
            more_events += 1;
            continue;
        }
        lines.push(Line {
            at: event.at,
            gap_s: tenth(gap),
            kind: event.kind,
            on_screen: data.screen_name(shown),
            what: describe(data, event),
            refused_text: event.refused_text.clone(),
            translated,
        });
    }
    Timeline {
        events: lines,
        skipped,
        more_events,
    }
}
