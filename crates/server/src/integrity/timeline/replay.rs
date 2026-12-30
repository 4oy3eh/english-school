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
    window::is_zero,
    writing::{PAUSE_S, truncation},
};

/// Most saves listed over all the answers, so an answer stays well within
/// Claude Code's limit (300 came to about 22k of its 25k tokens); the rest
/// are counted and read with `skip`.
pub const MAX_SAVES: usize = 200;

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
    /// Saves left out by `skip`.
    #[serde(skip_serializing_if = "is_zero")]
    pub skipped: usize,
    /// Saves past the 200 listed: read them with `skip`.
    pub more_saves: usize,
    /// Without `item` and `part`, the other answers with saves, not listed
    /// (choices, words): `Reading Part 5 q2 (item 812, 3 saves)`; name one
    /// as `item`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_listed: Vec<String>,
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

/// The saves of `item`; else of every answer of `part` with saves; else of
/// every Writing answer, the others named in `not_listed`. The first
/// `skip` saves over all the answers are left out.
#[must_use]
pub fn report(data: &Data, item: Option<i64>, part: Option<i64>, skip: usize) -> Replay {
    let (items, not_listed) =
        item.map_or_else(|| chosen(data, part), |item| (vec![item], Vec::new()));
    let mut to_skip = skip;
    let mut room = MAX_SAVES;
    let mut more_saves = 0;
    let mut answers = Vec::new();
    for item in items {
        let found = answer(data, item, to_skip, room);
        let skipped_here = to_skip.min(found.saves);
        to_skip -= skipped_here;
        room -= found.lines.len();
        more_saves += found.saves - skipped_here - found.lines.len();
        answers.push(found);
    }
    Replay {
        answers,
        skipped: skip - to_skip,
        more_saves,
        not_listed,
    }
}

/// The answers with saves to list without `item`: of `part` when given,
/// else the Writing ones; and the others, named.
fn chosen(data: &Data, part: Option<i64>) -> (Vec<i64>, Vec<String>) {
    let mut listed = Vec::new();
    let mut not_listed = Vec::new();
    for &item in &data.own().items {
        let Some(found) = data.items.get(&item) else {
            continue;
        };
        let saves = data.revisions.get(&item).map_or(0, Vec::len);
        if saves == 0 || part.is_some_and(|part| found.section_id != part) {
            continue;
        }
        if part.is_some() || found.skill == "writing" {
            listed.push(item);
        } else {
            let name = data.question_name(item);
            not_listed.push(format!("{name} (item {item}, {saves} saves)"));
        }
    }
    (listed, not_listed)
}

/// The saves of `item` past its first `skip`, at most `room` listed.
fn answer(data: &Data, item: i64, skip: usize, room: usize) -> Answer {
    let saves = data.revisions.get(&item).map_or(&[][..], Vec::as_slice);
    let texts = replay(saves);
    let mut lines = Vec::new();
    let mut before: Vec<char> = Vec::new();
    let mut last_at: Option<i64> = None;
    for (index, (save, after)) in saves.iter().zip(&texts).enumerate() {
        if lines.len() == room {
            break;
        }
        if index < skip {
            before = after.chars().collect();
            last_at = Some(save.at);
            continue;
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
