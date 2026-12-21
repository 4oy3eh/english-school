//! The exam as a student sitting a test gets it: the sections of the
//! test's papers with every item, without answer keys, rubrics or marks
//! (owner, 2026-12-21). The lesson room keeps the full exam: its check
//! reveals the keys.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::exams::{
    Section,
    content::{ReportedSkill, Skill, Stimulus},
    drawing::DrawingMode,
    item::{ChoiceOption, Item},
    papers::Paper,
};

/// A section of a test as its student sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct StudentSection {
    /// Section id.
    pub id: i64,
    /// Its title, such as "Part 1".
    pub title: String,
    /// The skill it tests.
    pub skill: Skill,
    /// The paper it is sat in.
    pub paper: Paper,
    /// The skill its marks count for when not its paper's.
    pub reported_skill: Option<ReportedSkill>,
    /// The passage, recording, pictures or pool its items refer to.
    pub stimulus: Stimulus,
    /// Its items in order.
    pub items: Vec<StudentItem>,
}

/// An item of a test as its student sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct StudentItem {
    /// Item id: the answers name it.
    pub id: i64,
    /// The question without its key.
    pub item: PublicItem,
}

/// A question without its answer key, rubric or marks. Reading an
/// [`Item`]'s JSON as this type drops them: serde skips fields it does not
/// know.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(tag = "item_type", rename_all = "snake_case")]
pub enum PublicItem {
    /// Choose one of the options.
    SingleChoice {
        /// The question.
        prompt: String,
        /// Asset id of a picture shown with the question.
        image: Option<String>,
        /// The options, in the attempt's own order when the item shuffles.
        options: Vec<ChoiceOption>,
    },
    /// Type the missing word or words.
    GapFill {
        /// The sentence or note with the gap.
        prompt: String,
        /// Asset id of a picture shown with the gap.
        image: Option<String>,
        /// Word formation: the word the answer is made from.
        stem_word: Option<String>,
        /// Most words the answer may have.
        max_words: Option<u8>,
        /// The answer is a number.
        numeric: bool,
    },
    /// Choose an option of the section's matching pool.
    Matching {
        /// The question.
        prompt: String,
    },
    /// Finish the second sentence with the key word.
    KeyWordTransformation {
        /// The sentence to transform.
        prompt: String,
        /// The word the answer must use unchanged.
        key_word: String,
        /// The second sentence with its gap marker.
        gapped_sentence: String,
        /// The text before the gap.
        before_gap: String,
        /// The text after the gap.
        after_gap: String,
        /// Fewest words of the answer, key word included.
        min_words: u8,
        /// Most words of the answer, key word included.
        max_words: u8,
    },
    /// Writing marked by a person or an AI model.
    OpenWriting {
        /// The task.
        prompt: String,
        /// Fewest words asked for.
        word_min: u32,
        /// What the text must cover.
        bullet_points: Vec<String>,
        /// One of a "choose one task" group.
        optional: bool,
    },
    /// Listen and colour a picture.
    ColourTask {
        /// The task.
        prompt: String,
        /// Asset id of the line art.
        asset_id: String,
        /// The colours offered.
        palette: Vec<String>,
    },
    /// A row the student marks or leaves.
    MarkToggle {
        /// The row.
        prompt: String,
        /// Asset id of a picture of the row.
        image: Option<String>,
    },
    /// Draw on a picture.
    Drawing {
        /// The task.
        prompt: String,
        /// Asset id of the picture under the drawing.
        asset_id: String,
        /// What the drawing asks for.
        mode: DrawingMode,
    },
}

/// `sections` of `papers` for the student of `attempt`, without keys.
///
/// # Errors
///
/// Fails when an item does not read as a [`PublicItem`], which a valid
/// [`Item`] always does.
pub fn student_sections(
    sections: Vec<Section>,
    papers: &[Paper],
    attempt: i64,
) -> Result<Vec<StudentSection>, serde_json::Error> {
    sections
        .into_iter()
        .filter(|section| papers.contains(&section.paper))
        .map(|section| {
            Ok(StudentSection {
                id: section.id,
                title: section.title,
                skill: section.skill,
                paper: section.paper,
                reported_skill: section.reported_skill,
                stimulus: section.stimulus,
                items: (section.items.into_iter())
                    .map(|item| {
                        Ok(StudentItem {
                            id: item.id,
                            item: public(item.item, attempt, item.id)?,
                        })
                    })
                    .collect::<Result<_, serde_json::Error>>()?,
            })
        })
        .collect()
}

/// `item` without its key: written as JSON and read back as a
/// [`PublicItem`], which has no field for a key, a rubric or marks, so
/// they are dropped. Single-choice options come in the order of `attempt`
/// when the item shuffles.
fn public(mut item: Item, attempt: i64, item_id: i64) -> Result<PublicItem, serde_json::Error> {
    if let Item::SingleChoice {
        options,
        shuffle_options: true,
        ..
    } = &mut item
    {
        options.sort_by_cached_key(|option| order_key(attempt, item_id, option.key()));
    }
    serde_json::from_value(serde_json::to_value(item)?)
}

/// Where an option of `item_id` goes in `attempt`'s order: FNV-1a of the
/// three, fixed across runs and Rust versions, so a reload keeps the order.
fn order_key(attempt: i64, item_id: i64, key: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let bytes = (attempt.to_le_bytes().into_iter())
        .chain(item_id.to_le_bytes())
        .chain(key.bytes());
    bytes.fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}
