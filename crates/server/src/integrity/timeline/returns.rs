//! `returns`: read questions answered within seconds of coming back to the
//! test, against the time a fast reader needs to read them (`fast_returns`
//! and `report_returns` of `review.py`).
//!
//! The owner's rule (2026-12-26): the student leaves, comes back and
//! within a second or two clicks the right answer to a question there was
//! no time to read before leaving. Once is chance; again and again means
//! the answers were known before the return. The app's own rule
//! (`presence::tab_switching`) counts answers within 2 s of a return; this
//! adds whether there was time to read the question.

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Placed, Share,
    away::return_of,
    clock::{away_between, clock_field},
    seconds, tenth,
    text::{item_words, read_item},
};
use crate::integrity::events::Kind;

/// Reading speed of a fast reader, words a minute: adult native silent
/// reading is 238 for non-fiction, 260 for fiction (Brysbaert 2019, 190
/// studies; `FAST_WPM` of `review.py`).
pub const FAST_WPM: f64 = 250.0;

/// Seconds to find the option and click it, on top of reading
/// (`CLICK_SECONDS` of `review.py`).
pub const CLICK_SECONDS: f64 = 2.0;

/// Most milliseconds from the return to the answer: the 2 s of the app's
/// rule (`presence`) and of `review.py`'s `within`.
const WITHIN_MS: i64 = 2_000;

/// Fewest milliseconds away that count (`least_away` of `review.py`).
const LEAST_AWAY_MS: i64 = 2_000;

/// Right answers too fast to read that make the sign strong (the owner's
/// rule, `review.py`).
const STRONG_AT: u32 = 3;

/// The returns answered right after coming back.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Returns {
    /// Each such return, in time order.
    pub returns: Vec<ReturnLine>,
    /// Of them, answered right with too little time to read the question.
    pub right_too_fast: u32,
    /// `strong` at 3 or more right too fast, else `isolated`.
    pub verdict: &'static str,
}

/// One read question answered within 2 s of a return after 2 s away or
/// more.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReturnLine {
    /// When the student left, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub left: i64,
    /// `hidden` or `blur`.
    pub kind: Kind,
    /// Seconds away.
    pub away_s: f64,
    /// Seconds from the return to the answer.
    pub answer_after_s: f64,
    /// The question.
    pub question: String,
    /// Its item id.
    pub item_id: i64,
    /// Words of its prompt and options (a picture's words are not counted).
    pub words: usize,
    /// Seconds the student had on screen for it before leaving: since the
    /// last answer to another question, the part shown or the page load,
    /// away time left out.
    pub before_s: f64,
    /// Seconds a fast reader needs to read it and click: 250 words a
    /// minute plus 2 s.
    pub needed_s: f64,
    /// Whether the key accepts the final answer; none without marks.
    pub right: Option<bool>,
    /// How many peers got it right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peers_right: Option<Share>,
    /// Less time on it before leaving than reading needs.
    pub too_fast: bool,
}

/// Where the student could start reading `item`, at the latest: the last
/// answer to another question, part shown or page load before the leave;
/// the first event when there is none (`reading_start` of `review.py`).
fn reading_start(before: &[Placed], item: Option<i64>) -> i64 {
    let start = (before.iter().rev()).find(|event| {
        matches!(event.kind, Kind::Part | Kind::PageLoad)
            || (event.kind == Kind::Answer && event.item_id != item)
    });
    start.or(before.first()).map_or(0, |event| event.at)
}

/// The returns of the attempt reviewed; with `part`, only questions of
/// that part, and the count is of those.
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Returns {
    let events = data.events(data.attempt);
    let mut returns = Vec::new();
    let mut away_until: Option<i64> = None;
    for (index, event) in events.iter().enumerate() {
        let back_kind = match event.kind {
            Kind::Hidden => Kind::Visible,
            Kind::Blur => Kind::Focus,
            _ => continue,
        };
        // A leave that starts while already away (`hidden` and `blur` of
        // one switch) counts once.
        if away_until.is_some_and(|until| event.at < until) {
            continue;
        }
        let Some(back) = return_of(events, index, back_kind) else {
            break;
        };
        away_until = Some(back.at);
        if let Some(line) = line(data, events, index, back) {
            returns.push(line);
        }
    }
    returns.retain(|line| {
        part.is_none_or(|part| {
            (data.items.get(&line.item_id)).is_some_and(|item| item.section_id == part)
        })
    });
    let right_too_fast = (returns.iter())
        .filter(|line| line.too_fast && line.right == Some(true))
        .count();
    let right_too_fast = u32::try_from(right_too_fast).unwrap_or(u32::MAX);
    let verdict = if right_too_fast >= STRONG_AT {
        "strong"
    } else {
        "isolated"
    };
    Returns {
        returns,
        right_too_fast,
        verdict,
    }
}

/// The line of the leave at `index` that ended at `back`, when a read
/// question was answered within 2 s after at least 2 s away.
fn line(data: &Data, events: &[Placed], index: usize, back: &Placed) -> Option<ReturnLine> {
    let leave = events.get(index)?;
    let away = back.at - leave.at;
    let answer = (events.iter().skip(index + 1))
        .find(|event| event.at >= back.at && event.kind == Kind::Answer)?;
    let item_id = answer.item_id?;
    let item = data.items.get(&item_id).filter(|item| read_item(item))?;
    let delay = answer.at - back.at;
    if away < LEAST_AWAY_MS || delay > WITHIN_MS {
        return None;
    }
    let before = events.get(..index).filter(|before| !before.is_empty());
    let start = reading_start(before.unwrap_or(std::slice::from_ref(leave)), Some(item_id));
    let before_s = seconds(leave.at - start - away_between(events, start, leave.at));
    let words = item_words(item);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a question has far fewer than 2^52 words"
    )]
    let needed_s = words as f64 / FAST_WPM * 60.0 + CLICK_SECONDS;
    let right = data.right_by_key(data.attempt, item_id);
    Some(ReturnLine {
        left: leave.at,
        kind: leave.kind,
        away_s: tenth(seconds(away)),
        answer_after_s: tenth(seconds(delay)),
        question: data.question_name(item_id),
        item_id,
        words,
        before_s: tenth(before_s),
        needed_s: tenth(needed_s),
        right,
        peers_right: data.peer_share(item_id),
        too_fast: before_s < needed_s,
    })
}
