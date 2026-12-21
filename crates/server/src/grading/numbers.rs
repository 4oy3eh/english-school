//! A number written in words is the same answer as in digits: `twelve` is
//! `12`, `twenty-one` and `twenty one` are `21`, `one hundred and five` is
//! `105`, `third` is `3rd`. Answers are compared by value, so `seven` never
//! equals `11`. Cardinals and ordinals 0 to 999 are read; `thousand`,
//! fractions and a tens and unit written as one word (`twentyone`) are not,
//! and digits are never rewritten (`05`, `7.30` stay).

/// A number read from words: its value, whether it is an ordinal, and the
/// index of the first word after it.
type Parsed = (u32, bool, usize);

/// `zero` to `nine`.
fn unit(word: &str) -> Option<u32> {
    let units = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    position(&units, word, 0)
}

/// `ten` to `nineteen`.
fn teen(word: &str) -> Option<u32> {
    let teens = [
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    position(&teens, word, 10)
}

/// `twenty` to `ninety`.
fn tens(word: &str) -> Option<u32> {
    let tens = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    position(&tens, word, 2).map(|tens| tens * 10)
}

/// `first` to `ninth`.
fn unit_ordinal(word: &str) -> Option<u32> {
    let ordinals = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
    ];
    position(&ordinals, word, 1)
}

/// `tenth` to `nineteenth`.
fn teen_ordinal(word: &str) -> Option<u32> {
    let ordinals = [
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
    ];
    position(&ordinals, word, 10)
}

/// `twentieth` to `ninetieth`.
fn tens_ordinal(word: &str) -> Option<u32> {
    let ordinals = [
        "twentieth",
        "thirtieth",
        "fortieth",
        "fiftieth",
        "sixtieth",
        "seventieth",
        "eightieth",
        "ninetieth",
    ];
    position(&ordinals, word, 2).map(|tens| tens * 10)
}

/// `first + index` of `word` in `words`.
fn position(words: &[&str], word: &str, first: u32) -> Option<u32> {
    let index = words.iter().position(|each| *each == word)?;
    u32::try_from(index).ok().map(|index| first + index)
}

/// The words of a text and what lies between them: `gaps[k]` comes before
/// `words[k]`, and the last gap after the last word.
struct Split<'a> {
    words: Vec<&'a str>,
    gaps: Vec<&'a str>,
}

impl<'a> Split<'a> {
    /// Splits `text` into runs of the letters `a` to `z` and the rest.
    fn new(text: &'a str) -> Self {
        let mut words = Vec::new();
        let mut gaps = Vec::new();
        let mut start = 0;
        let mut in_word = false;
        for (index, character) in text.char_indices() {
            if character.is_ascii_lowercase() != in_word {
                let piece = &text[start..index];
                if in_word {
                    words.push(piece);
                } else {
                    gaps.push(piece);
                }
                start = index;
                in_word = !in_word;
            }
        }
        if in_word {
            words.push(&text[start..]);
            gaps.push("");
        } else {
            gaps.push(&text[start..]);
        }
        Self { words, gaps }
    }

    /// Whether word `index` continues the number of the word before it:
    /// one space or hyphen between them.
    fn joined(&self, index: usize) -> bool {
        matches!(self.gaps.get(index), Some(&(" " | "-")))
    }

    /// The word at `index`, or `""` past the end.
    fn word(&self, index: usize) -> &str {
        self.words.get(index).copied().unwrap_or("")
    }

    /// A number 0 to 99 at word `index`, cardinal or ordinal.
    fn below_hundred(&self, index: usize) -> Option<Parsed> {
        let word = self.word(index);
        if let Some(value) = tens(word) {
            if self.joined(index + 1) {
                let next = self.word(index + 1);
                if let Some(more) = unit(next).filter(|more| *more > 0) {
                    return Some((value + more, false, index + 2));
                }
                if let Some(more) = unit_ordinal(next) {
                    return Some((value + more, true, index + 2));
                }
            }
            return Some((value, false, index + 1));
        }
        let cardinal = unit(word)
            .or_else(|| teen(word))
            .map(|value| (value, false));
        let ordinal = || {
            (unit_ordinal(word).or_else(|| teen_ordinal(word)))
                .or_else(|| tens_ordinal(word))
                .map(|value| (value, true))
        };
        cardinal
            .or_else(ordinal)
            .map(|(value, is_ordinal)| (value, is_ordinal, index + 1))
    }

    /// The longest number at word `index`; its last word may be an ordinal.
    fn number(&self, index: usize) -> Option<Parsed> {
        let word = self.word(index);
        let hundred = |next: &str| matches!(next, "hundred" | "hundredth");
        let (hundreds, at) = if (word == "a" || unit(word).is_some_and(|value| value > 0))
            && self.joined(index + 1)
            && hundred(self.word(index + 1))
        {
            (unit(word).unwrap_or(1), index + 1)
        } else if hundred(word) {
            (1, index)
        } else if word == "a" {
            return None;
        } else {
            return self.below_hundred(index);
        };
        let value = hundreds * 100;
        if self.word(at) == "hundredth" {
            return Some((value, true, at + 1));
        }
        let mut next = at + 1;
        if self.joined(next) && self.word(next) == "and" {
            next += 1;
        }
        if self.joined(next)
            && let Some((rest, is_ordinal, after)) = self.below_hundred(next)
            && rest > 0
        {
            return Some((value + rest, is_ordinal, after));
        }
        Some((value, false, at + 1))
    }
}

/// `st`, `and`, `rd` or `th` for `value`: 1st, 2nd, 3rd, 4th, 11th, 21st.
pub const fn ordinal_suffix(value: u32) -> &'static str {
    if matches!(value % 100, 11..=13) {
        return "th";
    }
    match value % 10 {
        1 => "st",
        2 => "and",
        3 => "rd",
        _ => "th",
    }
}

/// `text` (normalized) with every number written in words as digits, all
/// else kept character for character: `twelve apples` is `12 apples`.
pub fn canonical_numbers(text: &str) -> String {
    let split = Split::new(text);
    let mut out = String::with_capacity(text.len());
    out.push_str(split.gaps.first().copied().unwrap_or(""));
    let mut index = 0;
    while index < split.words.len() {
        let (piece, next) = match split.number(index) {
            Some((value, true, next)) => (format!("{value}{}", ordinal_suffix(value)), next),
            Some((value, false, next)) => (value.to_string(), next),
            None => (split.word(index).to_owned(), index + 1),
        };
        out.push_str(&piece);
        out.push_str(split.gaps.get(next).copied().unwrap_or(""));
        index = next;
    }
    out
}

#[cfg(test)]
#[path = "numbers_tests.rs"]
mod tests;
