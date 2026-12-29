//! `replay`: every save of an answer: when, the gap since the save before,
//! where the change starts, what it removed and what it put there, and
//! before a save that follows a pause the text as it stood around the
//! change (`report_replay` of `review.py`).

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data,
    clock::clock_field,
    saves::replay,
    seconds, tenth,
    text::{piece, shown},
    writing::{PAUSE_S, truncation},
};

/// Most saves listed over all the answers, so an answer stays within
/// Claude Code's limit; the rest are counted.
pub const MAX_SAVES: usize = 300;

/// Characters shown of what a save removed or put in.
const CHANGE_CHARS: usize = 60;

/// Characters of the text shown before a change that follows a pause.
const BEFORE_CHARS: usize = 150;

/// Characters of the text shown after it.
const AFTER_CHARS: usize = 80;

/// The saves of the answers asked for.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Replay {
    /// Each answer with saves.
    pub answers: Vec<Answer>,
    /// Saves past the 300 listed.
    pub more_saves: usize,
}

/// One answer's saves.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The question, `Writing Part 1 q1`.
    pub question: String,
    /// The item.
    pub item_id: i64,
    /// Its saves in all.
    pub saves: usize,
    /// Characters of the text the saves give.
    pub chars: usize,
    /// Each save listed, in order.
    pub lines: Vec<Save>,
    /// Set when the saves do not give the saved answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<String>,
}

/// One save.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Save {
    /// When, local.
    #[serde(serialize_with = "clock_field")]
    #[schemars(with = "String")]
    pub at: i64,
    /// Seconds since the save before.
    pub gap_s: f64,
    /// Which save, from 1.
    pub save: usize,
    /// Where the change starts, in characters.
    pub pos: usize,
    /// What it removed, cut in the middle past 60 characters; the
    /// student's text, fenced by `behaviour_timeline`.
    pub deleted: Option<String>,
    /// What it put there, cut the same way; fenced.
    pub inserted: Option<String>,
    /// After a pause of 8 s or more: the text as it stood, 150 characters
    /// before the change and 80 after, `… ▮ …`; fenced.
    pub text_at_pause: Option<String>,
}

/// The saves of `item`, else of every answer of the attempt reviewed with
/// saves (of `part` only, when given).
#[must_use]
pub fn report(data: &Data, item: Option<i64>, part: Option<i64>) -> Replay {
    let in_part = |item: &i64| {
        part.is_none_or(|part| data.items.get(item).is_some_and(|i| i.section_id == part))
    };
    let items: Vec<i64> = item.map_or_else(
        || {
            (data.own().items.iter())
                .filter(|item| data.revisions.contains_key(item) && in_part(item))
                .copied()
                .collect()
        },
        |item| vec![item],
    );
    let mut room = MAX_SAVES;
    let mut more_saves = 0;
    let mut answers = Vec::new();
    for item in items {
        let found = answer(data, item, room);
        room -= found.lines.len();
        more_saves += found.saves - found.lines.len();
        answers.push(found);
    }
    Replay {
        answers,
        more_saves,
    }
}

/// The saves of `item`, at most `room` listed.
fn answer(data: &Data, item: i64, room: usize) -> Answer {
    let saves = data.revisions.get(&item).map_or(&[][..], Vec::as_slice);
    let texts = replay(saves);
    let mut lines = Vec::new();
    let mut before: Vec<char> = Vec::new();
    let mut last_at: Option<i64> = None;
    for (index, (save, after)) in saves.iter().zip(&texts).enumerate() {
        if lines.len() == room {
            break;
        }
        let gap = last_at.map_or(0.0, |last| seconds(save.at - last));
        let start = save.pos.min(before.len());
        let removed = piece(&before, start, start + save.del);
        let paused = last_at.is_some() && gap >= PAUSE_S;
        let around = format!(
            "…{} ▮ {}…",
            shown(
                &piece(&before, start.saturating_sub(BEFORE_CHARS), start),
                BEFORE_CHARS
            ),
            shown(&piece(&before, start, start + AFTER_CHARS), AFTER_CHARS)
        );
        lines.push(Save {
            at: save.at,
            gap_s: tenth(gap),
            save: index + 1,
            pos: save.pos,
            deleted: (!removed.is_empty()).then(|| shown(&removed, CHANGE_CHARS)),
            inserted: (!save.ins.is_empty()).then(|| shown(&save.ins, CHANGE_CHARS)),
            text_at_pause: paused.then_some(around),
        });
        before = after.chars().collect();
        last_at = Some(save.at);
    }
    let last = texts.last().map_or("", String::as_str);
    Answer {
        question: data.question_name(item),
        item_id: item,
        saves: saves.len(),
        chars: last.chars().count(),
        lines,
        truncated: (!saves.is_empty())
            .then(|| truncation(data, item, last))
            .flatten(),
    }
}
