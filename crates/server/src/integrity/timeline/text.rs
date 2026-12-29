//! Words, paragraphs and names: how `review.py` counts a text and names a
//! question or a part.

use super::{Data, Item, Screen};

/// Words of a paragraph's start shown (`FIRST_WORDS` of `review.py`).
const FIRST_WORDS: usize = 6;

/// Whitespace as the paragraph rule counts it, the same in the runner's
/// `reading.ts`.
fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n')
}

/// A letter or a digit: a character of a word.
fn is_letter(character: char) -> bool {
    character.is_alphanumeric()
}

/// What joins two runs of letters into one word: an apostrophe or a hyphen.
fn is_joiner(character: char) -> bool {
    matches!(character, '\'' | '’' | '-')
}

/// The words of `text`: runs of letters and digits, with inner apostrophes
/// and hyphens (`WORD` of `review.py`).
#[must_use]
pub fn words(text: &str) -> usize {
    let characters: Vec<char> = text.chars().collect();
    let letter_at = |index: usize| characters.get(index).copied().is_some_and(is_letter);
    let mut count = 0;
    let mut index = 0;
    while index < characters.len() {
        if !letter_at(index) {
            index += 1;
            continue;
        }
        count += 1;
        loop {
            while letter_at(index) {
                index += 1;
            }
            let joined = characters.get(index).copied().is_some_and(is_joiner);
            if joined && letter_at(index + 1) {
                index += 1;
            } else {
                break;
            }
        }
    }
    count
}

/// The runs of whitespace of `text`: byte start, byte end and line breaks.
fn space_runs(text: &str) -> Vec<(usize, usize, usize)> {
    let mut runs = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    for (at, character) in text.char_indices() {
        match (is_space(character), open) {
            (true, None) => open = Some((at, usize::from(character == '\n'))),
            (true, Some((start, breaks))) => {
                open = Some((start, breaks + usize::from(character == '\n')));
            }
            (false, Some((start, breaks))) => {
                runs.push((start, at, breaks));
                open = None;
            }
            (false, None) => {}
        }
    }
    if let Some((start, breaks)) = open {
        runs.push((start, text.len(), breaks));
    }
    runs
}

/// A part's text in paragraphs as the runner counts them: outer whitespace
/// aside, it parts at blank lines, or at single line breaks in a text
/// without any (`paragraphs` of `review.py`, `reading.ts`).
#[must_use]
pub fn paragraphs(text: &str) -> Vec<&str> {
    let inner = text.trim_matches(is_space);
    if inner.is_empty() {
        return Vec::new();
    }
    let runs = space_runs(inner);
    let need = if runs.iter().any(|run| run.2 >= 2) {
        2
    } else {
        1
    };
    let mut found = Vec::new();
    let mut from = 0;
    for (start, end, breaks) in runs {
        if breaks >= need {
            found.push(inner.get(from..start).unwrap_or_default());
            from = end;
        }
    }
    found.push(inner.get(from..).unwrap_or_default());
    found
}

/// The start of a paragraph, with `…` when it goes on.
#[must_use]
pub fn first_words(paragraph: &str) -> String {
    let all: Vec<&str> = paragraph.split_whitespace().collect();
    let shown = all
        .iter()
        .take(FIRST_WORDS)
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    if all.len() > FIRST_WORDS {
        format!("{shown} …")
    } else {
        shown
    }
}

/// Words a student reads in a question: its prompt and its options' texts.
/// A picture has no words here, so the count is a floor (`item_words` of
/// `review.py`).
#[must_use]
pub fn item_words(item: &Item) -> usize {
    let prompt = item.content.get("prompt").and_then(|value| value.as_str());
    let options = (item
        .content
        .get("options")
        .and_then(|value| value.as_array()))
    .into_iter()
    .flatten()
    .filter_map(|option| option.get("text").and_then(|value| value.as_str()));
    prompt.into_iter().chain(options).map(words).sum()
}

/// Whether an item is a question read on screen: not Listening, not
/// Writing, no text with a word minimum (`read_item` of `review.py`).
#[must_use]
pub fn read_item(item: &Item) -> bool {
    !matches!(item.skill.as_str(), "listening" | "writing")
        && item.content.get("word_min").is_none()
}

/// A part's title before its subtitle: `Reading Part 1 – Question 3` is
/// part of `Reading Part 1` (`SUBTITLE` of `review.py`).
#[must_use]
pub fn part_title(title: &str) -> &str {
    let characters: Vec<(usize, char)> = title.char_indices().collect();
    let space_at = |index: usize| {
        characters
            .get(index)
            .is_some_and(|(_, c)| c.is_whitespace())
    };
    for (index, (_, character)) in characters.iter().enumerate() {
        let dash = matches!(character, '–' | '—' | '-');
        if dash && index > 0 && space_at(index - 1) && space_at(index + 1) {
            let mut start = index - 1;
            while start > 0 && space_at(start - 1) {
                start -= 1;
            }
            let byte = characters.get(start).map_or(0, |(at, _)| *at);
            return title.get(..byte).unwrap_or(title);
        }
    }
    title
}

impl Data {
    /// A question by its part and number, `Reading Part 2 q3`; empty for
    /// an unknown item.
    #[must_use]
    pub fn question_name(&self, item: i64) -> String {
        self.items.get(&item).map_or_else(String::new, |found| {
            format!("{} q{}", found.title, found.position + 1)
        })
    }

    /// What `screen` shows, in words: a part's title, `review`, `loading`
    /// or `unknown`.
    #[must_use]
    pub fn screen_name(&self, screen: Screen) -> String {
        match screen {
            Screen::Unknown => "unknown".to_owned(),
            Screen::Loading => "loading".to_owned(),
            Screen::Review => "review".to_owned(),
            Screen::Part(section) => self.part_name(section),
        }
    }

    /// A part's title, or `part <id>` when unknown.
    #[must_use]
    pub fn part_name(&self, section: i64) -> String {
        (self.titles.get(&section)).map_or_else(|| format!("part {section}"), Clone::clone)
    }

    /// Paragraphs `from`..=`to` of part `section` in words: the part, the
    /// paragraphs counted from 1 and their first words.
    #[must_use]
    pub fn para_text(&self, section: Option<i64>, (from, to): (i16, i16)) -> String {
        let span = if from == to {
            format!("¶{}", from + 1)
        } else {
            format!("¶{}–{}", from + 1, to + 1)
        };
        let text = section.and_then(|section| self.texts.get(&section));
        let found = paragraphs(text.map_or("", String::as_str));
        let mut indexes = vec![from];
        if to != from {
            indexes.push(to);
        }
        let starts: Vec<String> = (indexes.iter())
            .filter_map(|index| {
                usize::try_from(*index)
                    .ok()
                    .and_then(|index| found.get(index))
            })
            .map(|paragraph| format!("\"{}\"", first_words(paragraph)))
            .collect();
        let part = section.map_or_else(|| "review".to_owned(), |section| self.part_name(section));
        let starts = if found.is_empty() {
            "(no text)".to_owned()
        } else {
            starts.join(" … ")
        };
        format!("{part} {span} {starts}").trim_end().to_owned()
    }
}

/// A text on one line: line breaks as ¶ (`flat` of `review.py`).
#[must_use]
pub fn flat(text: &str) -> String {
    text.replace('\r', "").replace('\n', "¶")
}

/// A piece of text for one line, line breaks as ¶, cut in the middle with
/// … when longer than `limit` characters (`shown` of `review.py`).
#[must_use]
pub fn shown(text: &str, limit: usize) -> String {
    let characters: Vec<char> = flat(text).chars().collect();
    if characters.len() <= limit {
        return characters.into_iter().collect();
    }
    let half = limit / 2;
    let head: String = characters.iter().take(half).collect();
    let tail: String = characters.iter().skip(characters.len() - half).collect();
    format!("{head}…{tail}")
}

/// Characters `from..to` of `characters`, clamped to its length.
#[must_use]
pub fn piece(characters: &[char], from: usize, to: usize) -> String {
    let to = to.min(characters.len());
    characters
        .get(from.min(to)..to)
        .unwrap_or_default()
        .iter()
        .collect()
}
