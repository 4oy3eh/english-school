//! The behaviour timeline (step 4b of `docs/MCP.md`): the numbers the
//! `integrity-review` skill's `review.py` computed from a CSV export, now
//! computed by the server from the same tables, for the MCP tool
//! `behaviour_timeline`.
//!
//! - `clock`: each page's events on one clock, the part on screen, the
//!   stays on a part, the time away within a span;
//! - `text`: words, paragraphs, question and part names;
//! - [`away`], [`parts`], [`returns`], [`pace`], [`window`],
//!   [`translated`]: the reports `away`, `parts`, `returns`, `pace`,
//!   `where` and `translated` of `review.py`;
//! - [`listening`]: each Listening answer against its clues, the report
//!   `listening` of `review.py`;
//! - [`writing`], [`replay`], [`devices`], [`every`]: the reports
//!   `writing`, `replay`, `devices` and `timeline` of `review.py`, from
//!   the answers' saves ([`saves`]), the browsers' ids and every event;
//! - [`finished`]: the parts a student finished, for `inbox`;
//! - [`screening`]: the signs each attempt of a test tripped, for the MCP
//!   tool `integrity_flags`;
//! - [`load`]: reading an attempt and its peers from the database.
//!
//! Everything but `load` (and `devices::load`) is pure and tested in `tests.rs`. The constants
//! are `review.py`'s, with the same names where it has one, so the numbers
//! match what the skill printed before.

pub mod away;
mod clock;
pub mod devices;
pub mod every;
pub mod finished;
pub mod listening;
pub mod load;
pub mod pace;
pub mod parts;
pub mod replay;
pub mod returns;
pub mod saves;
pub mod screening;
mod text;
pub mod translated;
pub mod window;
pub mod writing;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_saves;

use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::Serialize;

pub use clock::{Placed, Screen, local_clock, local_day, local_moment, place};

/// An item of an exam version, as the reports read it.
#[derive(Clone, Debug)]
pub struct Item {
    /// The part (section) it is in.
    pub section_id: i64,
    /// Its order in the part, from 0.
    pub position: i32,
    /// The part's title.
    pub title: String,
    /// `reading`, `listening` or `writing`.
    pub skill: String,
    /// Its content without the id, as one comparable text: the same
    /// question in another group's test has another id and the same key
    /// (`content_key` of `review.py`).
    pub key: String,
    /// Its content as stored.
    pub content: serde_json::Value,
}

/// An item's marks.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// The marks now, a teacher's change included; none while a person or
    /// the AI has not marked it.
    pub awarded: Option<f64>,
    /// The most it can get.
    pub max: f64,
    /// The key's own marks, before any teacher's change.
    pub by_key: Option<f64>,
}

/// One attempt as the reports read it.
#[derive(Clone, Debug, Default)]
pub struct Attempt {
    /// Its test.
    pub test_id: i64,
    /// Its items in the order the student met them (part, then item).
    pub items: Vec<i64>,
    /// Its events on one clock, in time order ([`place`]).
    pub events: Vec<Placed>,
    /// When each part was first on screen, by section, in milliseconds
    /// since the epoch (the server's clock).
    pub seen: HashMap<i64, i64>,
    /// Its marks by item.
    pub marks: HashMap<i64, Mark>,
    /// The players' last states, by recording.
    pub tracks: listening::Tracks,
    /// The saves of each Listening answer in order, by item.
    pub saves: HashMap<i64, Vec<listening::Save>>,
}

/// The attempt reviewed and its peers.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// The attempt reviewed.
    pub attempt: i64,
    /// Every item of every attempt's exam version.
    pub items: HashMap<i64, Item>,
    /// Every part's title, by section.
    pub titles: HashMap<i64, String>,
    /// Every part's text (none for a recording or pictures), by section.
    pub texts: HashMap<i64, String>,
    /// The attempt and its peers, by id.
    pub attempts: BTreeMap<i64, Attempt>,
    /// The saved answers of the attempt reviewed, by item.
    pub answers: HashMap<i64, String>,
    /// The saves of the attempt reviewed, in order, by item.
    pub revisions: HashMap<i64, Vec<saves::Revision>>,
    /// The recording each Listening part starts, by section.
    pub recordings: HashMap<i64, String>,
    /// The clues of each Listening item that has them, by item.
    pub heard: HashMap<i64, listening::Heard>,
}

/// How many peers got a question right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Share {
    /// Peers whose marks are full.
    pub right: u32,
    /// Peers with marks for it.
    pub of: u32,
}

impl Data {
    /// The attempt reviewed; empty when it was not loaded.
    #[must_use]
    pub fn own(&self) -> &Attempt {
        static EMPTY: std::sync::LazyLock<Attempt> = std::sync::LazyLock::new(Attempt::default);
        self.attempts.get(&self.attempt).unwrap_or(&EMPTY)
    }

    /// The events of attempt `attempt`, in time order.
    #[must_use]
    pub fn events(&self, attempt: i64) -> &[Placed] {
        self.attempts
            .get(&attempt)
            .map_or(&[], |found| found.events.as_slice())
    }

    /// The peers' attempts: every attempt loaded but the one reviewed.
    pub fn peers(&self) -> impl Iterator<Item = (&i64, &Attempt)> {
        (self.attempts.iter()).filter(|(id, _)| **id != self.attempt)
    }

    /// Whether the key accepts attempt `attempt`'s final answer to `item`,
    /// before any teacher's change; none when the item has no marks
    /// (`right_by_key` of `review.py`).
    #[must_use]
    pub fn right_by_key(&self, attempt: i64, item: i64) -> Option<bool> {
        let mark = self.attempts.get(&attempt)?.marks.get(&item)?;
        let given = mark.by_key.or(mark.awarded);
        Some(given.is_some_and(|given| given >= mark.max))
    }

    /// How many peers got the question `item` right, the same question in
    /// another test included (matched by [`Item::key`]); none when no peer
    /// has marks for it (`peer_share` of `review.py`).
    #[must_use]
    pub fn peer_share(&self, item: i64) -> Option<Share> {
        let key = self.items.get(&item).map(|found| found.key.as_str());
        let same = |other: i64| other == item || key.is_some_and(|key| self.key_of(other) == key);
        let (mut right, mut of) = (0, 0);
        for (_, peer) in self.peers() {
            for (&other, mark) in &peer.marks {
                if let (true, Some(awarded)) = (same(other), mark.awarded) {
                    of += 1;
                    right += u32::from(awarded >= mark.max);
                }
            }
        }
        (of > 0).then_some(Share { right, of })
    }

    /// The content key of item `item`, empty when unknown.
    fn key_of(&self, item: i64) -> &str {
        self.items.get(&item).map_or("", |found| found.key.as_str())
    }
}

/// The median of `values`; none when empty.
#[must_use]
pub fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        length if length % 2 == 1 => sorted.get(middle).copied(),
        _ => Some(f64::midpoint(
            *sorted.get(middle - 1)?,
            *sorted.get(middle)?,
        )),
    }
}

/// `seconds` rounded to a tenth, for an answer.
#[must_use]
pub fn tenth(seconds: f64) -> f64 {
    (seconds * 10.0).round() / 10.0
}

/// Milliseconds as seconds.
#[must_use]
pub fn seconds(ms: i64) -> f64 {
    // An attempt's spans are far below 2^52 ms, so the cast is exact.
    #[expect(
        clippy::cast_precision_loss,
        reason = "spans of an attempt are far below 2^52 milliseconds"
    )]
    let ms = ms as f64;
    ms / 1000.0
}
