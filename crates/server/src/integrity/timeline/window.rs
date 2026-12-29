//! `window`: where the student was between two moments: the part on screen
//! at the start, the paragraphs last on screen before it, every event in
//! between, the time on screen per part and the time away (`report_where`
//! of `review.py`).

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Placed, Screen,
    clock::{away_between, clock_field, screen_at, visits},
    seconds, tenth,
};
use crate::integrity::events::Kind;

/// Most events listed, so an answer stays well within Claude Code's limit
/// (300 came to about 20k of its 25k tokens); a longer window says how many
/// more there were, read with `skip`.
pub const MAX_EVENTS: usize = 200;

/// The window.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Window {
    /// Its start, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub from: i64,
    /// Its end, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub to: i64,
    /// What was on screen at the start.
    pub part_at_start: String,
    /// The paragraphs last on screen before the start, when the last view
    /// before it was paragraphs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraphs_before: Option<Moment>,
    /// Every event in the window but a device's info, at most 200.
    pub events: Vec<Moment>,
    /// Events left out by `skip`.
    #[serde(skip_serializing_if = "is_zero")]
    pub skipped: usize,
    /// Events past the 200 listed: read them with `skip`.
    #[serde(skip_serializing_if = "is_zero")]
    pub more_events: usize,
    /// Seconds on screen per part (or `review`) within the window.
    pub on_screen: Vec<OnScreen>,
    /// Seconds away (another tab or window) within the window.
    pub away_s: f64,
}

/// An event of the window.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Moment {
    /// When, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// What happened.
    pub kind: Kind,
    /// What it concerns: the part shown, the question with its characters,
    /// the paragraphs with their first words, the browser of a page load,
    /// the language of a translation and what showed it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    /// A refused paste: the text the student tried to paste, its first
    /// 4000 code points; fenced as a student's text by `behaviour_timeline`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused_text: Option<String>,
}

/// A part's time on screen in the window.
#[derive(Debug, Serialize, JsonSchema)]
pub struct OnScreen {
    /// The part's title, or `review`.
    pub part: String,
    /// Seconds.
    pub seconds: f64,
}

/// Whether `count` is zero, to leave it out.
#[must_use]
pub const fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// What `event` concerns, in words (`describe` of `review.py`).
pub(super) fn describe(data: &Data, event: &Placed) -> String {
    match event.kind {
        Kind::PageLoad | Kind::DeviceInfo => event.detail.clone(),
        Kind::InputStats => {
            let question = event.item_id.map(|item| data.question_name(item));
            let counts = event.stats.map(|stats| super::writing::stats_text(&stats));
            let parts: Vec<String> = [question, counts].into_iter().flatten().collect();
            parts.join(" ")
        }
        Kind::Part => data.screen_name(event.section_id.map_or(Screen::Review, Screen::Part)),
        Kind::Para => data.para_text(event.section_id, event.paras.unwrap_or_default()),
        Kind::Translated => super::translated::signs_text(event),
        _ => {
            let question = event.item_id.map(|item| data.question_name(item));
            let chars = event.chars.map(|chars| chars.to_string());
            let input = (event.kind == Kind::Insert).then(|| event.detail.clone());
            let parts: Vec<String> = [question, chars, input].into_iter().flatten().collect();
            parts.join(" ").trim().to_owned()
        }
    }
}

/// `event` as a moment of the window.
fn moment(data: &Data, event: &Placed) -> Moment {
    Moment {
        at: event.at,
        kind: event.kind,
        what: describe(data, event),
        refused_text: event.refused_text.clone(),
    }
}

/// The window `from`..=`to` of the attempt reviewed, its first `skip`
/// events left out.
#[must_use]
pub fn report(data: &Data, (from, to): (i64, i64), skip: usize) -> Window {
    let events = data.events(data.attempt);
    let views_before = (events.iter()).rfind(|event| {
        matches!(event.kind, Kind::Para | Kind::Part | Kind::PageLoad) && event.at < from
    });
    let paragraphs_before =
        (views_before.filter(|event| event.kind == Kind::Para)).map(|event| moment(data, event));
    let inside: Vec<&Placed> = (events.iter())
        .filter(|event| from <= event.at && event.at <= to && !event.kind.is_summary())
        .collect();
    let skipped = skip.min(inside.len());
    let listed = (inside.iter().skip(skipped).take(MAX_EVENTS))
        .map(|event| moment(data, event))
        .collect();
    let mut on_screen: Vec<OnScreen> = Vec::new();
    for (shown, start, end) in visits(events) {
        let overlap = end.min(to) - start.max(from);
        if overlap <= 0 {
            continue;
        }
        let part = shown.map_or_else(|| "review".to_owned(), |section| data.part_name(section));
        match on_screen.iter_mut().find(|known| known.part == part) {
            Some(known) => known.seconds += seconds(overlap),
            None => on_screen.push(OnScreen {
                part,
                seconds: seconds(overlap),
            }),
        }
    }
    for known in &mut on_screen {
        known.seconds = tenth(known.seconds);
    }
    Window {
        from,
        to,
        part_at_start: data.screen_name(screen_at(events, from)),
        paragraphs_before,
        events: listed,
        skipped,
        more_events: (inside.len() - skipped).saturating_sub(MAX_EVENTS),
        on_screen,
        away_s: tenth(seconds(away_between(events, from, to))),
    }
}
