//! The item types of an exam: each question with its answer key, as the
//! previous version's export writes it (`contracts/content.py` there). The
//! same types check an imported file and describe the API, so the page and
//! the importer cannot disagree. Fields not shown yet (spelling rules,
//! rejected forms) stay in the stored JSON for the grading step.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    content::Level,
    drawing::{DrawingMode, DrawingTarget},
};
use crate::flashcards::grade::is_correct;

/// One option of a single-choice item.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChoiceOption {
    /// A text option.
    Text {
        /// The letter the answer key names.
        key: String,
        /// The option's text.
        text: String,
    },
    /// A picture option.
    Image {
        /// The letter the answer key names.
        key: String,
        /// Asset id of the picture.
        asset_id: String,
        /// Text for screen readers.
        #[serde(default)]
        alt: Option<String>,
    },
}

impl ChoiceOption {
    /// The letter the answer key names.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Text { key, .. } | Self::Image { key, .. } => key,
        }
    }
}

/// One accepted answer of a key word transformation, in the two halves
/// Cambridge marks separately (a mark each). Alternatives of a half are
/// listed side by side.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct KwtAnswer {
    /// Accepted texts of the first half.
    pub part_a: Vec<String>,
    /// Accepted texts of the second half.
    pub part_b: Vec<String>,
}

/// Who marks a piece of writing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GradeMode {
    /// An AI model, checked by the teacher.
    #[default]
    Llm,
    /// The teacher.
    Manual,
}

/// A question of a section, with its answer key. `points` is what a fully
/// right answer earns; a file without it gets the old version's default.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "item_type", rename_all = "snake_case")]
pub enum Item {
    /// Choose one of the options.
    SingleChoice {
        /// The question.
        prompt: String,
        /// Asset id of a picture shown with the question.
        #[serde(default)]
        image: Option<String>,
        /// The options in their authored order.
        options: Vec<ChoiceOption>,
        /// Key of the correct option.
        correct: String,
        /// Each student gets the options in their own order; `false` keeps
        /// the printed order (yes / no, pictures in a row).
        #[serde(default = "yes")]
        #[schema(required = true)]
        shuffle_options: bool,
        /// Marks for a right answer.
        #[serde(default = "one")]
        #[schema(required = true)]
        points: u8,
    },
    /// Type the missing word or words.
    GapFill {
        /// The sentence or note with the gap.
        prompt: String,
        /// Asset id of a picture shown with the gap.
        #[serde(default)]
        image: Option<String>,
        /// Answers that are correct.
        accepted: Vec<String>,
        /// Misspellings Cambridge also accepts.
        #[serde(default)]
        #[schema(required = true)]
        accepted_variants: Vec<String>,
        /// Word formation: the word the answer is made from, such as
        /// `COMPETE`.
        #[serde(default)]
        stem_word: Option<String>,
        /// Most words the answer may have; shown to the student.
        #[serde(default)]
        max_words: Option<u8>,
        /// The answer is a number: phones open the number keyboard.
        #[serde(default)]
        #[schema(required = true)]
        numeric: bool,
        /// Answers that earn `partial_points` (incomplete but close).
        #[serde(default)]
        #[schema(required = true)]
        partial: Vec<String>,
        /// Marks of a partial answer; none means half of `points`.
        #[serde(default)]
        partial_points: Option<f64>,
        /// Marks for a right answer.
        #[serde(default = "one")]
        #[schema(required = true)]
        points: u8,
    },
    /// Choose an option of the section's matching pool.
    Matching {
        /// The question.
        prompt: String,
        /// Key of the correct pool option.
        correct: String,
        /// Marks for a right answer.
        #[serde(default = "one")]
        #[schema(required = true)]
        points: u8,
    },
    /// Key word transformation (B2–C2 Use of English): finish the second
    /// sentence with the key word so it means the same as the first.
    KeyWordTransformation {
        /// The sentence to transform.
        prompt: String,
        /// The word the answer must use unchanged, such as `IDEA`.
        key_word: String,
        /// The second sentence with one gap marker (`____`).
        gapped_sentence: String,
        /// The text of `gapped_sentence` before the gap; filled when read.
        #[serde(default)]
        #[schema(required = true)]
        before_gap: String,
        /// The text of `gapped_sentence` after the gap; filled when read.
        #[serde(default)]
        #[schema(required = true)]
        after_gap: String,
        /// Accepted answers.
        answers: Vec<KwtAnswer>,
        /// Fewest words of the answer, key word included; a file without it
        /// gets the level's Cambridge limit when read.
        #[serde(default)]
        #[schema(required = true)]
        min_words: u8,
        /// Most words of the answer, key word included; as `min_words`.
        #[serde(default)]
        #[schema(required = true)]
        max_words: u8,
        /// Marks for a right answer (one per half).
        #[serde(default = "two")]
        #[schema(required = true)]
        points: u8,
    },
    /// Writing marked by a person or an AI model.
    OpenWriting {
        /// The task.
        prompt: String,
        /// Fewest words asked for.
        word_min: u32,
        /// What the text must cover.
        #[serde(default)]
        #[schema(required = true)]
        bullet_points: Vec<String>,
        /// Guidance for marking; never shown to students.
        rubric: String,
        /// Who marks it.
        #[serde(default)]
        #[schema(required = true)]
        grade_mode: GradeMode,
        /// One of a "choose one task" group: left blank, it is not marked.
        #[serde(default)]
        #[schema(required = true)]
        optional: bool,
        /// Marks of a perfect text.
        #[serde(default = "five")]
        #[schema(required = true)]
        points: u8,
    },
    /// Listen and colour a picture (Young Learners); the teacher marks it.
    ColourTask {
        /// The task.
        prompt: String,
        /// Asset id of the line art to colour.
        asset_id: String,
        /// The colours offered: CSS colour names or `#` hex.
        #[serde(default = "palette")]
        #[schema(required = true)]
        palette: Vec<String>,
        /// What should be coloured how; guidance for the teacher.
        #[serde(default)]
        #[schema(required = true)]
        key: String,
        /// Marks of a fully right picture.
        #[serde(default = "five")]
        #[schema(required = true)]
        points: u8,
    },
    /// A row the student marks or leaves (the reasoning tests). Marked per
    /// section: a wrong mark cancels a right one.
    MarkToggle {
        /// The row, such as `3874 — 3847`.
        prompt: String,
        /// Asset id of a picture of the row.
        #[serde(default)]
        image: Option<String>,
        /// The row should be marked.
        correct: bool,
    },
    /// Draw on a picture (the reasoning tests).
    Drawing {
        /// The task.
        prompt: String,
        /// Asset id of the picture under the drawing.
        asset_id: String,
        /// What the drawing asks for.
        mode: DrawingMode,
        /// The answer key; its mode is `mode`.
        target: DrawingTarget,
        /// Marks for a right drawing.
        #[serde(default = "one")]
        #[schema(required = true)]
        points: u8,
    },
}

/// `true`, as a serde default.
const fn yes() -> bool {
    true
}

/// One mark, the default of an objective item.
const fn one() -> u8 {
    1
}

/// Two marks, the default of a key word transformation.
const fn two() -> u8 {
    2
}

/// Five marks, the default of writing and colouring.
const fn five() -> u8 {
    5
}

/// The old version's colours of a colouring task.
fn palette() -> Vec<String> {
    ["blue", "green", "red", "brown"].map(String::from).to_vec()
}

/// Fewest and most words of a key word transformation at `level`,
/// key word included (Cambridge handbooks); B2's elsewhere.
const fn kwt_word_limits(level: Level) -> (u8, u8) {
    match level {
        Level::C1Advanced => (3, 6),
        Level::C2Proficiency => (3, 8),
        _ => (2, 5),
    }
}

impl Item {
    /// Fills what depends on the exam: the word limits of a key word
    /// transformation from `level`, and its sentence split at the gap.
    pub fn for_level(&mut self, level: Level) {
        if let Self::KeyWordTransformation {
            gapped_sentence,
            before_gap,
            after_gap,
            min_words,
            max_words,
            ..
        } = self
        {
            let (fewest, most) = kwt_word_limits(level);
            if *min_words == 0 {
                *min_words = fewest;
            }
            if *max_words == 0 {
                *max_words = most;
            }
            let gap = gap_markers(gapped_sentence).into_iter().next();
            if let Some((before, after)) = gap.and_then(|gap| {
                Some((
                    gapped_sentence.get(..gap.start)?,
                    gapped_sentence.get(gap.end..)?,
                ))
            }) {
                before.clone_into(before_gap);
                after.clone_into(after_gap);
            }
        }
    }

    /// Marks for a fully right answer.
    #[must_use]
    pub const fn points(&self) -> u8 {
        match self {
            Self::SingleChoice { points, .. }
            | Self::GapFill { points, .. }
            | Self::Matching { points, .. }
            | Self::KeyWordTransformation { points, .. }
            | Self::OpenWriting { points, .. }
            | Self::ColourTask { points, .. }
            | Self::Drawing { points, .. } => *points,
            Self::MarkToggle { .. } => 1,
        }
    }

    /// Asset ids of the pictures the item shows.
    #[must_use]
    pub fn assets(&self) -> Vec<&str> {
        match self {
            Self::SingleChoice { image, options, .. } => image
                .iter()
                .map(String::as_str)
                .chain(options.iter().filter_map(|option| match option {
                    ChoiceOption::Image { asset_id, .. } => Some(asset_id.as_str()),
                    ChoiceOption::Text { .. } => None,
                }))
                .collect(),
            Self::GapFill { image, .. } | Self::MarkToggle { image, .. } => {
                image.iter().map(String::as_str).collect()
            }
            Self::ColourTask { asset_id, .. } | Self::Drawing { asset_id, .. } => vec![asset_id],
            Self::Matching { .. }
            | Self::KeyWordTransformation { .. }
            | Self::OpenWriting { .. } => Vec::new(),
        }
    }

    /// Whether `answer` is fully right: `None` for an item a person marks
    /// (writing, colouring, drawing). A mark-the-row answer is `1` for
    /// marked; case and extra spaces of typed answers are ignored.
    #[must_use]
    pub fn check_answer(&self, answer: &str) -> Option<bool> {
        Some(match self {
            Self::SingleChoice { correct, .. } | Self::Matching { correct, .. } => {
                answer == correct
            }
            Self::GapFill {
                accepted,
                accepted_variants,
                ..
            } => typed(accepted)
                .chain(typed(accepted_variants))
                .any(|expected| is_correct(answer, expected)),
            Self::KeyWordTransformation { answers, .. } => answers.iter().any(|pattern| {
                typed(&pattern.part_a).any(|first| {
                    let whole = |second: &String| format!("{first} {second}");
                    typed(&pattern.part_b).any(|second| is_correct(answer, &whole(second)))
                })
            }),
            Self::MarkToggle { correct, .. } => (answer == "1") == *correct,
            Self::OpenWriting { .. } | Self::ColourTask { .. } | Self::Drawing { .. } => {
                return None;
            }
        })
    }

    /// Checks the answer key and the limits of an item read with
    /// [`Item::for_level`]; `pool` holds the keys of the section's
    /// matching pool.
    ///
    /// # Errors
    ///
    /// Names the first problem found.
    pub fn check(&self, pool: &[&str]) -> Result<(), String> {
        if !(1..=20).contains(&self.points()) {
            return Err("points must be 1 to 20".into());
        }
        match self {
            Self::SingleChoice {
                options, correct, ..
            } => check_choice(options, correct),
            Self::GapFill { .. } => check_gap(self),
            Self::Matching { correct, .. } if !pool.contains(&correct.as_str()) => Err(format!(
                "the answer key {correct} is not an option of the section's matching pool"
            )),
            Self::KeyWordTransformation { .. } => check_kwt(self),
            Self::OpenWriting { word_min: 0, .. } => Err("a writing task needs word_min".into()),
            Self::ColourTask { palette, .. } => check_palette(palette),
            Self::Drawing { mode, target, .. } if *mode != target.mode() => {
                Err("the drawing's mode and its target's mode differ".into())
            }
            Self::Drawing { target, .. } => target.check(),
            Self::Matching { .. } | Self::OpenWriting { .. } | Self::MarkToggle { .. } => Ok(()),
        }
    }
}

/// The accepted texts that are not blank: an entry the editor added and
/// left empty accepts nothing.
fn typed(texts: &[String]) -> impl Iterator<Item = &String> {
    texts.iter().filter(|text| !text.trim().is_empty())
}

/// At least two options, and the key names one of them.
fn check_choice(options: &[ChoiceOption], correct: &str) -> Result<(), String> {
    if options.len() < 2 {
        return Err("a single-choice item needs at least two options".into());
    }
    if options.iter().any(|option| option.key() == correct) {
        Ok(())
    } else {
        Err(format!("the answer key {correct} names no option"))
    }
}

/// An accepted answer, a word limit of 1 to 10, partial marks below the
/// full ones.
fn check_gap(item: &Item) -> Result<(), String> {
    let Item::GapFill {
        accepted,
        max_words,
        partial_points,
        points,
        ..
    } = item
    else {
        return Ok(());
    };
    if typed(accepted).next().is_none() {
        return Err("a gap-fill item needs an accepted answer".into());
    }
    if max_words.is_some_and(|most| !(1..=10).contains(&most)) {
        return Err("max_words must be 1 to 10".into());
    }
    if partial_points.is_some_and(|part| part <= 0.0 || part >= f64::from(*points)) {
        return Err("partial_points must be above 0 and below the item's points".into());
    }
    Ok(())
}

/// A key word, one gap, accepted answers with both halves typed, and
/// word limits that fit together.
fn check_kwt(item: &Item) -> Result<(), String> {
    let Item::KeyWordTransformation {
        key_word,
        gapped_sentence,
        answers,
        min_words,
        max_words,
        ..
    } = item
    else {
        return Ok(());
    };
    if key_word.trim().is_empty() {
        return Err("a key word transformation needs its key word".into());
    }
    if gap_markers(gapped_sentence).len() != 1 {
        return Err("the gapped sentence needs exactly one gap (____)".into());
    }
    let has_halves = |answer: &KwtAnswer| {
        typed(&answer.part_a).next().is_some() && typed(&answer.part_b).next().is_some()
    };
    if answers.is_empty() || !answers.iter().all(has_halves) {
        return Err("a key word transformation needs answers with both halves".into());
    }
    if !(1..=*max_words).contains(min_words) || *max_words > 12 {
        return Err("the word limits must be 1 ≤ min_words ≤ max_words ≤ 12".into());
    }
    Ok(())
}

/// At least one colour, each a CSS colour name or `#` with 3 or 6 hex
/// digits: they reach the page's styles.
fn check_palette(palette: &[String]) -> Result<(), String> {
    let is_colour = |colour: &String| match colour.strip_prefix('#') {
        Some(hex) => [3, 6].contains(&hex.len()) && hex.chars().all(|c| c.is_ascii_hexdigit()),
        None => !colour.is_empty() && colour.chars().all(|c| c.is_ascii_lowercase()),
    };
    match palette.iter().find(|colour| !is_colour(colour)) {
        _ if palette.is_empty() => Err("a colouring task needs colours".into()),
        Some(colour) => Err(format!("{colour} is not a colour name or #hex")),
        None => Ok(()),
    }
}

/// A run of one mark character in a sentence.
struct Run {
    mark: char,
    start: usize,
    end: usize,
    count: usize,
}

/// Byte ranges of the gap markers of a sentence: three or more underscores
/// or dots in a row, or ellipsis characters (`…`).
fn gap_markers(sentence: &str) -> Vec<Range<usize>> {
    let is_gap = |run: &Run| run.mark == '…' || run.count >= 3;
    let mut gaps = Vec::new();
    let mut current: Option<Run> = None;
    for (start, mark) in sentence.char_indices() {
        let end = start + mark.len_utf8();
        match current.as_mut() {
            Some(run) if run.mark == mark => {
                run.end = end;
                run.count += 1;
            }
            _ => {
                gaps.extend(current.take().filter(is_gap).map(|run| run.start..run.end));
                if matches!(mark, '_' | '.' | '…') {
                    current = Some(Run {
                        mark,
                        start,
                        end,
                        count: 1,
                    });
                }
            }
        }
    }
    gaps.extend(current.filter(is_gap).map(|run| run.start..run.end));
    gaps
}

#[cfg(test)]
#[path = "item_tests.rs"]
mod tests;
