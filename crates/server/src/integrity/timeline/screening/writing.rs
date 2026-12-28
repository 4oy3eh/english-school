//! A long Writing text typed with no pause to think and never revised, at
//! a high mark (`writing_no_pause`): retyping from another screen looks
//! like this. From the saves (`answer_revisions`): a save comes a second
//! after typing stops.

use super::{
    super::{Data, seconds, text::words},
    Extra, Flag, Revision, Tier, count,
    load::replay,
};

/// Words from which a text is long enough for the sign (an A2 Key text is
/// 25 to 35 words, a B1 one about 100).
const LONG_TEXT_WORDS: usize = 50;

/// A pause to think: this many seconds between two saves (the owner's
/// 20 s).
const PAUSE_S: f64 = 20.0;

/// Deleted characters under this share of the final text, with no change
/// before the text's end, is no revising: a learner deletes more.
const REVISED_SHARE: f64 = 0.03;

/// A high mark: this share of the most.
const HIGH_MARK: f64 = 0.8;

/// How a text was typed.
struct Typing {
    /// Its words at the end.
    words: usize,
    /// Its saves.
    saves: usize,
    /// The longest gap between two saves, in seconds.
    longest_s: f64,
    /// Characters deleted in all.
    deleted: usize,
    /// Changes before the text's end.
    inside: usize,
    /// Its characters at the end.
    chars: usize,
    /// Minutes from the first save to the last.
    minutes: f64,
}

/// How the saves `saves` typed their text.
fn typing(saves: &[Revision]) -> Typing {
    let texts = replay(saves);
    let mut length = 0;
    let (mut deleted, mut inside) = (0, 0);
    for (save, text) in saves.iter().zip(&texts) {
        deleted += save.del;
        inside += usize::from(save.pos + save.del < length);
        length = text.chars().count();
    }
    let longest_s = (saves.windows(2))
        .filter_map(|pair| pair.first().zip(pair.get(1)))
        .map(|(first, second)| seconds(second.at - first.at))
        .fold(0.0, f64::max);
    let span = (saves.first().zip(saves.last())).map_or(0, |(first, last)| last.at - first.at);
    let last = texts.last().map_or("", String::as_str);
    Typing {
        words: words(last),
        saves: saves.len(),
        longest_s,
        deleted,
        inside,
        chars: last.chars().count(),
        minutes: seconds(span) / 60.0,
    }
}

/// Each long text with no pause of [`PAUSE_S`] and no revising: annul at
/// a high mark, suspicion while it is not marked yet.
pub(super) fn check(data: &Data, extra: &Extra, flags: &mut Vec<Flag>) {
    for &item in &data.own().items {
        let Some(question) = data.items.get(&item) else {
            continue;
        };
        if question.skill != "writing" && question.content.get("word_min").is_none() {
            continue;
        }
        let typed = typing(extra.saves(data.attempt, item));
        let revised =
            typed.inside > 0 || count(typed.deleted) >= REVISED_SHARE * count(typed.chars);
        if typed.words < LONG_TEXT_WORDS || typed.saves < 2 || typed.longest_s >= PAUSE_S || revised
        {
            continue;
        }
        let mark = data.own().marks.get(&item);
        let share = mark.and_then(|mark| Some(mark.awarded? / mark.max));
        let tier = match share {
            Some(share) if share >= HIGH_MARK => Tier::Annul,
            Some(_) => continue,
            None => Tier::Suspicion,
        };
        flags.push(flag(data, item, &typed, share, tier));
    }
}

/// The flag of `item` typed as `typed`, marked `share` of the most.
fn flag(data: &Data, item: i64, typed: &Typing, share: Option<f64>, tier: Tier) -> Flag {
    let marked = share.map_or_else(
        || "not marked yet".to_owned(),
        |share| format!("marked {:.0} %", share * 100.0),
    );
    let evidence = format!(
        "{}: {} words in {:.1} minutes over {} saves, never a pause of 20 s (the longest \
         {:.0} s), {} characters deleted, no change before the end; {marked}.",
        data.question_name(item),
        typed.words,
        typed.minutes,
        typed.saves,
        typed.longest_s,
        typed.deleted
    );
    let numbers = [
        ("words", count(typed.words)),
        ("saves", count(typed.saves)),
        ("longest_pause_s", typed.longest_s),
        ("deleted_chars", count(typed.deleted)),
        ("minutes", typed.minutes),
        ("mark_share", share.unwrap_or(0.0)),
    ];
    let part = data.items.get(&item).map(|question| question.section_id);
    Flag::new("writing_no_pause", tier, part, &numbers, evidence)
}
