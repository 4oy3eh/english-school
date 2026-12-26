//! Tests of the splices of answer revisions: each kind of edit, texts in
//! Cyrillic and with emoji counted in code points, and random edit
//! sequences that replay from an empty text to the last one.

use super::splice::{Splice, apply, diff};

/// The splice that turns `old` into `new`, which must exist.
fn splice(old: &str, new: &str) -> Splice {
    diff(old, new).expect("the texts differ")
}

/// A splice of `pos`, `del` and `ins`.
fn at(pos: usize, del: usize, ins: &str) -> Splice {
    Splice {
        pos,
        del,
        ins: ins.to_owned(),
    }
}

/// Each text of `texts` made from the one before by its splice, starting
/// from an empty text, as the review script replays them.
fn replay(texts: &[String]) {
    let mut text = String::new();
    let mut before = String::new();
    for next in texts {
        if let Some(change) = diff(&before, next) {
            text = apply(&text, &change).expect("the splice fits the text");
        }
        assert_eq!(&text, next, "after {before:?}");
        before.clone_from(next);
    }
}

#[test]
fn an_insert_keeps_the_start_and_the_end() {
    assert_eq!(splice("hello world", "hello big world"), at(6, 0, "big "));
    assert_eq!(splice("", "abc"), at(0, 0, "abc"));
    assert_eq!(splice("abc", "abcd"), at(3, 0, "d"));
}

#[test]
fn a_delete_inserts_nothing() {
    assert_eq!(splice("hello big world", "hello world"), at(6, 4, ""));
    assert_eq!(splice("abc", ""), at(0, 3, ""));
    assert_eq!(splice("aaa", "aa"), at(2, 1, ""));
}

#[test]
fn a_replace_removes_and_inserts() {
    assert_eq!(splice("the cat sat", "the dog sat"), at(4, 3, "dog"));
    assert_eq!(splice("abc", "xyz"), at(0, 3, "xyz"));
}

#[test]
fn an_equal_text_is_no_splice() {
    assert_eq!(diff("same", "same"), None);
    assert_eq!(diff("", ""), None);
}

#[test]
fn cyrillic_counts_code_points_not_bytes() {
    assert_eq!(splice("Привет мир", "Привет, мир"), at(6, 0, ","));
    assert_eq!(splice("дом", "дым"), at(1, 1, "ы"));
    replay(&["Я".into(), "Я пишу".into(), "Мы пишем".into(), "Мы".into()]);
}

#[test]
fn emoji_count_as_their_code_points() {
    assert_eq!(splice("I 👍 it", "I 👍👍 it"), at(3, 0, "👍"));
    // A flag is two code points, as Python counts it.
    assert_eq!(splice("a🇺🇦b", "ab"), at(1, 2, ""));
    replay(&["👍".into(), "👍🏽 ok".into(), "ok".into()]);
}

#[test]
fn a_splice_past_the_end_does_not_apply() {
    assert_eq!(apply("abc", &at(4, 0, "x")), None);
    assert_eq!(apply("abc", &at(2, 2, "")), None);
    assert_eq!(apply("abc", &at(3, 0, "d")), Some("abcd".to_owned()));
}

/// A small deterministic generator, so a failing sequence repeats.
struct Steps(u64);

impl Steps {
    /// The next number below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(bound.max(1)).unwrap()).unwrap()
    }
}

/// `text` with a random insert, delete or replace of a few code points.
fn edit(text: &str, steps: &mut Steps) -> String {
    const LETTERS: [char; 10] = ['a', ' ', 'я', 'ї', '\n', '👍', 'é', 'z', '.', '🇺'];
    let mut chars: Vec<char> = text.chars().collect();
    let start = steps.below(chars.len() + 1);
    let removed = steps.below(4).min(chars.len() - start);
    let inserted: Vec<char> = (0..steps.below(5))
        .map(|_| LETTERS[steps.below(LETTERS.len())])
        .collect();
    chars.splice(start..start + removed, inserted);
    chars.into_iter().collect()
}

#[test]
fn random_edits_replay_to_every_text() {
    for seed in 1_u64..=50 {
        let mut steps = Steps(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut texts = Vec::new();
        let mut text = String::new();
        for _ in 0..200 {
            text = edit(&text, &mut steps);
            texts.push(text.clone());
        }
        replay(&texts);
    }
}
