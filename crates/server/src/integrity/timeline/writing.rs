//! `writing`: how each Writing text was typed: its span, speed, saves, the
//! largest single insert, what was deleted, how the keyboard put the text
//! in, and every pause placed in the text as it stood then
//! (`report_writing` and `writing_by_revisions` of `review.py`).
//!
//! A save comes a second after typing stops, so the gap between two saves
//! is the typing of the second plus the pause before it. Learners pause
//! between ideas and before hard words; retyping from another screen gives
//! even runs with pauses in mid-sentence, at the seams of the source's
//! chunks. An attempt without saves (before 2026-12-26) falls back to its
//! answer events: a pause is then placed by the share of typing done
//! before it, so its place is approximate.

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data, Placed,
    clock::{clock_field, clock_option},
    median,
    saves::{Revision, replay},
    seconds, tenth,
    text::{piece, shown},
};
use crate::integrity::events::{InputStats, Kind};

/// Seconds between two saves that make a pause (`--pause` of
/// `review.py`, 8 by default).
pub const PAUSE_S: f64 = 8.0;

/// Characters of the text shown before a pause's place.
const BEFORE_CHARS: usize = 30;

/// Characters of the text shown after a pause's place.
const AFTER_CHARS: usize = 20;

/// Characters of the largest insert shown.
const INSERT_CHARS: usize = 80;

/// Characters shown of what a save after a pause deleted.
const DELETED_CHARS: usize = 30;

/// One Writing text.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Text {
    /// The question, `Writing Part 1 q1`.
    pub question: String,
    /// The item.
    pub item_id: i64,
    /// Whether the pauses come from the saves, placed exactly; false: from
    /// the answer events (an attempt before 2026-12-26), placed by the
    /// share of typing before them.
    pub exact: bool,
    /// The first save, local.
    #[serde(serialize_with = "clock_option")]
    #[schemars(with = "Option<String>")]
    pub from: Option<i64>,
    /// The last save, local.
    #[serde(serialize_with = "clock_option")]
    #[schemars(with = "Option<String>")]
    pub to: Option<i64>,
    /// Characters of the final text.
    pub chars: usize,
    /// Characters per minute of typing (the gaps under a pause); none
    /// with fewer than two saves.
    pub chars_per_typing_minute: Option<f64>,
    /// Saves (or answer events, when not exact).
    pub saves: usize,
    /// The largest single insert, when exact.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub largest_insert: Option<Insert>,
    /// Characters deleted in all, when exact.
    pub deleted_chars: usize,
    /// Saves that deleted something, when exact.
    pub deleting_saves: usize,
    /// How the keyboard put the text in; none before 2026-12-28.
    pub keyboard: Option<Keyboard>,
    /// Each pause of [`PAUSE_S`] or more.
    pub pauses: Vec<Pause>,
    /// The median of the gaps under a pause, in seconds, and how many.
    pub short_gaps: Option<Gaps>,
    /// Set when the saves do not give the saved answer: the log stops at
    /// 20 000 saves or 4 MB, and what follows the last save is unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<String>,
}

/// The largest single insert of a text.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Insert {
    /// Its characters.
    pub chars: usize,
    /// When, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// Which save, from 1.
    pub save: usize,
    /// What it put in, cut in the middle past 80 characters; the
    /// student's text, fenced by `behaviour_timeline`.
    pub text: Option<String>,
}

/// A pause in a text.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Pause {
    /// Its length in seconds.
    pub seconds: f64,
    /// When it began (the save before it), local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// The text around its place, `… ▮ …`, 30 characters before and 20
    /// after, line breaks as ¶; the student's text, fenced.
    pub context: Option<String>,
    /// What the save after it deleted, when it deleted; fenced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then_deletes: Option<String>,
}

/// The gaps between saves under a pause.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Gaps {
    /// Their median, in seconds.
    pub median_s: f64,
    /// How many.
    pub count: usize,
}

/// How a text arrived from the keyboard, summed over its `input_stats`.
#[derive(Debug, Default, Serialize, JsonSchema)]
pub struct Keyboard {
    /// Inputs of one character: typed one by one.
    pub typed: i32,
    /// Inputs of 2 to 11 characters: a suggested word, swipe typing.
    pub words: i32,
    /// Their characters.
    pub word_chars: i32,
    /// Inputs of 12 characters or more: dictation, a phrase.
    pub phrases: i32,
    /// Their characters.
    pub phrase_chars: i32,
    /// Replacements (autocorrect, a spelling suggestion).
    pub replaced: i32,
    /// The replacing words' characters.
    pub replaced_chars: i32,
    /// The characters that came as whole words or phrases over the final
    /// text, at most 100: on a phone a third or more says the keyboard
    /// wrote the words (suggestions, swipe, dictation, not told apart).
    pub whole_percent: u32,
}

/// Every Writing text of the attempt reviewed; with `part`, those of that
/// part only.
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Vec<Text> {
    let writing = (data.own().items.iter()).filter(|item| {
        data.items.get(item).is_some_and(|found| {
            found.skill == "writing" && part.is_none_or(|part| found.section_id == part)
        })
    });
    (writing.copied())
        .map(|item| match data.revisions.get(&item) {
            Some(saves) if !saves.is_empty() => by_saves(data, item, saves),
            _ => by_answers(data, item),
        })
        .collect()
}

/// The gaps between consecutive moments `times`, in seconds.
fn gaps(times: &[i64]) -> Vec<f64> {
    (times.windows(2))
        .filter_map(|pair| pair.first().zip(pair.get(1)))
        .map(|(first, second)| seconds(second - first))
        .collect()
}

/// Seconds of typing in `gaps`: those under a pause, at least one.
fn typing_s(gaps: &[f64]) -> f64 {
    let typing: f64 = gaps.iter().filter(|gap| **gap < PAUSE_S).sum();
    if typing > 0.0 { typing } else { 1.0 }
}

/// The median of the gaps under a pause.
fn short_gaps(gaps: &[f64]) -> Option<Gaps> {
    let small: Vec<f64> = gaps.iter().copied().filter(|gap| *gap < PAUSE_S).collect();
    median(&small).map(|median| Gaps {
        median_s: tenth(median),
        count: small.len(),
    })
}

/// Characters a minute over `typing` seconds.
fn rate(chars: usize, typing: f64) -> f64 {
    // A text's length is far below 2^52, so the cast is exact.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a text's length is far below 2^52"
    )]
    let chars = chars as f64;
    (chars / (typing / 60.0)).round()
}

/// The text around place `spot` of `text`, `… ▮ …`.
fn context(text: &[char], spot: usize) -> String {
    let before = piece(text, spot.saturating_sub(BEFORE_CHARS), spot);
    let after = piece(text, spot, spot + AFTER_CHARS);
    format!(
        "…{} ▮ {}…",
        shown(&before, BEFORE_CHARS),
        shown(&after, AFTER_CHARS)
    )
}

/// A text from its saves, the pauses placed exactly.
fn by_saves(data: &Data, item: i64, saves: &[Revision]) -> Text {
    let texts = replay(saves);
    let times: Vec<i64> = saves.iter().map(|save| save.at).collect();
    let gaps = gaps(&times);
    let last = texts.last().map_or("", String::as_str);
    let chars = last.chars().count();
    let deleted = deleted_texts(saves, &texts);
    let mut pauses = Vec::new();
    for (index, gap) in gaps.iter().enumerate() {
        let (Some(before), Some(after)) = (saves.get(index), saves.get(index + 1)) else {
            continue;
        };
        if *gap >= PAUSE_S {
            let then: Vec<char> = texts.get(index).map_or(Vec::new(), |t| t.chars().collect());
            let removed = deleted.get(index + 1).filter(|removed| !removed.is_empty());
            pauses.push(Pause {
                seconds: tenth(*gap),
                at: before.at,
                context: Some(context(&then, after.pos)),
                then_deletes: removed.map(|removed| shown(removed, DELETED_CHARS)),
            });
        }
    }
    Text {
        question: data.question_name(item),
        item_id: item,
        exact: true,
        from: times.first().copied(),
        to: times.last().copied(),
        chars,
        chars_per_typing_minute: (saves.len() > 1).then(|| rate(chars, typing_s(&gaps))),
        saves: saves.len(),
        largest_insert: largest(saves),
        deleted_chars: deleted.iter().map(|removed| removed.chars().count()).sum(),
        deleting_saves: deleted.iter().filter(|removed| !removed.is_empty()).count(),
        keyboard: keyboard(data.events(data.attempt), item, chars),
        pauses,
        short_gaps: short_gaps(&gaps),
        truncated: truncation(data, item, last),
    }
}

/// What each save removed, from the text before it.
fn deleted_texts(saves: &[Revision], texts: &[String]) -> Vec<String> {
    let mut before: Vec<char> = Vec::new();
    let mut removed = Vec::with_capacity(saves.len());
    for (save, after) in saves.iter().zip(texts) {
        let start = save.pos.min(before.len());
        removed.push(piece(&before, start, start + save.del));
        before = after.chars().collect();
    }
    removed
}

/// The largest single insert of `saves`.
fn largest(saves: &[Revision]) -> Option<Insert> {
    let (index, save) = (saves.iter().enumerate())
        .filter(|(_, save)| !save.ins.is_empty())
        .max_by_key(|(index, save)| (save.ins.chars().count(), std::cmp::Reverse(*index)))?;
    Some(Insert {
        chars: save.ins.chars().count(),
        at: save.at,
        save: index + 1,
        text: Some(shown(&save.ins, INSERT_CHARS)),
    })
}

/// A note when the saves do not give the saved answer.
pub(super) fn truncation(data: &Data, item: i64, replayed: &str) -> Option<String> {
    let saved = data.answers.get(&item).map_or("", String::as_str);
    (saved != replayed).then(|| {
        format!(
            "the saves give {} chars, the saved answer has {}: what follows the last save is unknown",
            replayed.chars().count(),
            saved.chars().count()
        )
    })
}

/// A text from its answer events, the pauses placed by the share of typing
/// before them.
fn by_answers(data: &Data, item: i64) -> Text {
    let events = data.events(data.attempt);
    let times: Vec<i64> = (events.iter())
        .filter(|event| event.kind == Kind::Answer && event.item_id == Some(item))
        .map(|event| event.at)
        .collect();
    let text: Vec<char> = (data.answers.get(&item).map_or("", String::as_str))
        .chars()
        .filter(|character| *character != '\r')
        .collect();
    let gaps = gaps(&times);
    let typing = typing_s(&gaps);
    let mut pauses = Vec::new();
    let mut done = 0.0;
    for (gap, at) in gaps.iter().zip(&times) {
        if *gap >= PAUSE_S {
            // The share of typing is between 0 and 1 of the text's length.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "a share of the text's length, between 0 and its length"
            )]
            let spot = (text.len() as f64 * done / typing) as usize;
            pauses.push(Pause {
                seconds: tenth(*gap),
                at: *at,
                context: Some(context(&text, spot)),
                then_deletes: None,
            });
        } else {
            done += gap;
        }
    }
    Text {
        question: data.question_name(item),
        item_id: item,
        exact: false,
        from: times.first().copied(),
        to: times.last().copied(),
        chars: text.len(),
        chars_per_typing_minute: (times.len() > 1).then(|| rate(text.len(), typing)),
        saves: times.len(),
        largest_insert: None,
        deleted_chars: 0,
        deleting_saves: 0,
        keyboard: keyboard(events, item, text.len()),
        pauses,
        short_gaps: short_gaps(&gaps),
        truncated: None,
    }
}

/// The keyboard's counts for `item` summed over `events`, with the share
/// of the final text of `chars` that came as whole words or phrases; none
/// without counts (`input_stats_line` of `review.py`).
fn keyboard(events: &[Placed], item: i64, chars: usize) -> Option<Keyboard> {
    let counts = (events.iter())
        .filter(|event| event.kind == Kind::InputStats && event.item_id == Some(item))
        .filter_map(|event| event.stats);
    let mut sum: Option<Keyboard> = None;
    for stats in counts {
        let total = sum.get_or_insert_with(Keyboard::default);
        total.typed += stats.typed;
        total.words += stats.words;
        total.word_chars += stats.word_chars;
        total.phrases += stats.phrases;
        total.phrase_chars += stats.phrase_chars;
        total.replaced += stats.replaced;
        total.replaced_chars += stats.replaced_chars;
    }
    let mut total = sum?;
    let whole = usize::try_from(total.word_chars + total.phrase_chars).unwrap_or(0);
    let percent = (whole * 100).checked_div(chars).unwrap_or(0).min(100);
    total.whole_percent = u32::try_from(percent).unwrap_or(100);
    Some(total)
}

/// Keyboard counts in words: `300 typed one by one, 2 words at once (18
/// chars), 1 phrases at once (40 chars), 1 replaced (4 chars)`
/// (`stats_text` of `review.py`).
#[must_use]
pub fn stats_text(stats: &InputStats) -> String {
    format!(
        "{} typed one by one, {} words at once ({} chars), {} phrases at once ({} chars), {} replaced ({} chars)",
        stats.typed,
        stats.words,
        stats.word_chars,
        stats.phrases,
        stats.phrase_chars,
        stats.replaced,
        stats.replaced_chars
    )
}
