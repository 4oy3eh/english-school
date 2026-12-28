//! Text from outside the student's typing: a refused paste
//! (`refused_paste`) and text that came in without typing
//! (`text_without_typing`).

use super::{
    super::{Data, local_clock},
    Extra, Flag, Tier, count, section_of,
};
use crate::{
    grading::normalize,
    integrity::{events::Kind, rules},
};

/// Refused texts shown at most …
const TEXTS_SHOWN: usize = 3;

/// … each cut to this many characters (the whole length is a number).
const TEXT_CHARS: usize = 200;

/// One insert of this many characters is a big one: the rules' own
/// threshold for text that came without typing.
const BIG_INSERT_CHARS: i64 = rules::INSERTED_MIN_CHARS;

/// Both checks on the attempt `data.attempt`.
pub(super) fn check(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    refused(data, extra, flags);
    inserts(data, flags);
}

/// Any refused paste: suspicion, with its length, its text cut, and
/// whether the text is in the question's final answer (a refused word
/// typed in by hand).
fn refused(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    let pastes: Vec<_> = (data.events(data.attempt).iter())
        .filter(|event| event.kind == Kind::PasteBlocked)
        .collect();
    let Some(first) = pastes.first() else {
        return;
    };
    let largest = pastes.iter().filter_map(|paste| paste.chars).max();
    let in_answer = (pastes.iter())
        .filter(|paste| {
            let (Some(item), Some(text)) = (paste.item_id, paste.refused_text.as_deref()) else {
                return false;
            };
            let (text, answer) = (normalize(text), normalize(extra.answer(data.attempt, item)));
            !text.is_empty() && answer.contains(&text)
        })
        .count();
    let without_text = pastes.iter().filter(|paste| paste.refused_text.is_none());
    let where_first = first.item_id.map_or_else(
        || "outside a question".to_owned(),
        |item| data.question_name(item),
    );
    let evidence = format!(
        "{} refused paste(s) from outside the test, the largest {} characters, the first at {} \
         into {where_first}; {in_answer} of them in the final answer of their question{}.",
        pastes.len(),
        largest.unwrap_or(0),
        local_clock(first.at),
        if without_text.count() > 0 {
            " (some were recorded before their text was kept)"
        } else {
            ""
        },
    );
    let numbers = [
        ("refused", count(pastes.len())),
        ("largest_chars", f64::from(largest.unwrap_or(0))),
        ("in_final_answer", count(in_answer)),
    ];
    let part = first.item_id.and_then(|item| section_of(data, item));
    let mut flag = Flag::new("refused_paste", Tier::Suspicion, part, &numbers, evidence);
    flag.texts = (pastes.iter())
        .filter_map(|paste| paste.refused_text.as_deref())
        .take(TEXTS_SHOWN)
        .map(cut)
        .collect();
    flags.push(flag);
}

/// `text` cut to [`TEXT_CHARS`] characters, with `…` when longer.
fn cut(text: &str) -> String {
    let mut shown: String = text.chars().take(TEXT_CHARS).collect();
    if text.chars().nth(TEXT_CHARS).is_some() {
        shown.push('…');
    }
    shown
}

/// One insert of [`BIG_INSERT_CHARS`] or more, or any a script made:
/// annul. Short replacements stay out: a phone keyboard's suggestion
/// replaces a word the same way.
fn inserts(data: &Data, flags: &mut Vec<Flag>) {
    let big: Vec<_> = (data.events(data.attempt).iter())
        .filter(|event| event.kind == Kind::Insert)
        .filter(|event| {
            event.scripted == Some(true) || i64::from(event.chars.unwrap_or(0)) >= BIG_INSERT_CHARS
        })
        .collect();
    let Some(largest) = big.iter().max_by_key(|event| event.chars.unwrap_or(0)) else {
        return;
    };
    let scripted = big
        .iter()
        .filter(|event| event.scripted == Some(true))
        .count();
    let chars = largest.chars.unwrap_or(0);
    let question = largest
        .item_id
        .map_or_else(String::new, |item| data.question_name(item));
    let evidence = format!(
        "{} input(s) without typing ({scripted} by a script); the largest {chars} characters \
         as `{}` into {question} at {}.",
        big.len(),
        largest.detail,
        local_clock(largest.at),
    );
    let numbers = [
        ("inserts", count(big.len())),
        ("largest_chars", f64::from(chars)),
        ("scripted", count(scripted)),
    ];
    let part = largest.item_id.and_then(|item| section_of(data, item));
    flags.push(Flag::new(
        "text_without_typing",
        Tier::Annul,
        part,
        &numbers,
        evidence,
    ));
}
