//! `translated`: each time the browser translated the test page, how long,
//! into which language, what showed it, and the questions answered while
//! the page was translated (`report_translated` of `review.py`). Since the
//! app asks every translator not to translate its pages (owner,
//! 2026-12-28), a translation means the student turned it on: the
//! integrity review annuls the answers given during it. Before that change
//! the pages did not ask, so a translation then was the app's fault.

use schemars::JsonSchema;
use serde::Serialize;

use super::{Data, Placed, seconds, tenth};
use crate::integrity::events::Kind;

/// One translation of the page.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Translation {
    /// When it began, local.
    #[serde(serialize_with = "super::clock::clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// Seconds until the page was back in its own language; none when it
    /// never came back on that page (it was closed or reloaded, or the
    /// events end translated).
    pub lasted_s: Option<f64>,
    /// How it ended: `untranslated`, `page_load` (a reload or another
    /// page load), or none while it lasted to the last event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_by: Option<Kind>,
    /// The language translated into, when the page told it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated_to: Option<String>,
    /// What showed it: `class`, `lang`, `font`, `sentinel`.
    pub detected_by: String,
    /// The questions answered on that page while it was translated, each
    /// once, in the order first answered: their answers are annulled.
    pub answered_while_translated: Vec<String>,
}

/// A translation's language and signs in words: `ru by class,lang`, `?`
/// for an unknown language.
#[must_use]
pub fn signs_text(event: &Placed) -> String {
    let lang = event.translated_to.as_deref().unwrap_or("?");
    let signs = event.detected_by.as_deref().unwrap_or_default();
    format!("{lang} by {signs}")
}

/// The event that ends the translation at `index`: an `untranslated` of
/// its page, or any page load (the page was reloaded or closed).
fn end_of(events: &[Placed], index: usize) -> Option<&Placed> {
    let start = events.get(index)?;
    (events.iter().skip(index + 1)).find(|event| {
        event.kind == Kind::PageLoad
            || (event.kind == Kind::Untranslated && event.page == start.page)
    })
}

/// Every translation of the attempt reviewed; with `part`, only the
/// questions of that part are listed, and only translations during which
/// one of them was answered.
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Vec<Translation> {
    let events = data.events(data.attempt);
    let in_part = |item: i64| {
        part.is_none_or(|part| data.items.get(&item).is_some_and(|i| i.section_id == part))
    };
    let mut found = Vec::new();
    for (index, event) in events.iter().enumerate() {
        if event.kind != Kind::Translated {
            continue;
        }
        let end = end_of(events, index);
        let until = end.map_or(i64::MAX, |end| end.at);
        let mut answered: Vec<i64> = Vec::new();
        let during = (events.iter().skip(index + 1)).take_while(|later| later.at < until);
        for later in during.filter(|later| later.kind == Kind::Answer && later.page == event.page) {
            if let Some(item) = later
                .item_id
                .filter(|item| in_part(*item) && !answered.contains(item))
            {
                answered.push(item);
            }
        }
        if part.is_some() && answered.is_empty() {
            continue;
        }
        found.push(Translation {
            at: event.at,
            lasted_s: end.map(|end| tenth(seconds(end.at - event.at))),
            ended_by: end.map(|end| end.kind),
            translated_to: event.translated_to.clone(),
            detected_by: event.detected_by.clone().unwrap_or_default(),
            answered_while_translated: (answered.iter())
                .map(|item| data.question_name(*item))
                .collect(),
        });
    }
    found
}

/// Whether each of `events` is an answer given on a page while it was
/// translated (`translated_answers` of `review.py`).
#[must_use]
pub fn answered_while_translated(events: &[Placed]) -> Vec<bool> {
    let mut marked = vec![false; events.len()];
    for (index, event) in events.iter().enumerate() {
        if event.kind != Kind::Translated {
            continue;
        }
        let until = end_of(events, index).map_or(i64::MAX, |end| end.at);
        for (later, slot) in (events.iter().zip(marked.iter_mut()))
            .skip(index + 1)
            .take_while(|(later, _)| later.at < until)
        {
            *slot |= later.kind == Kind::Answer && later.page == event.page;
        }
    }
    marked
}
