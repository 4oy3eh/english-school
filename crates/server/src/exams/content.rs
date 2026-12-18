//! The content of an exam as the server reads it: levels, the stimulus of a
//! section and the item types. The same types check an imported file and
//! describe the API, so the page and the importer cannot disagree.
//!
//! The file format is the export of the previous Python version
//! (`contracts/content.py` there). Fields the server does not use yet are
//! ignored here but kept in the database (`exam_items.content`).

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use utoipa::ToSchema;

/// Cambridge level of an exam (`IQ` is the old version's reasoning test).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Level {
    /// Pre A1 Starters (Young Learners).
    PreA1Starters,
    /// A1 Movers (Young Learners).
    A1Movers,
    /// A2 Flyers (Young Learners).
    A2Flyers,
    /// A2 Key.
    A2Key,
    /// B1 Preliminary.
    B1Preliminary,
    /// B2 First.
    B2First,
    /// C1 Advanced.
    C1Advanced,
    /// C2 Proficiency.
    C2Proficiency,
    /// Reasoning test of the old version; no Cambridge scale.
    Iq,
}

/// The paper a section belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Skill {
    /// Reading (and Use of English).
    Reading,
    /// Listening: the section plays a recording.
    Listening,
    /// Writing.
    Writing,
}

/// Whether students can get the exam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Imported, waiting for a teacher's preview and approval.
    Draft,
    /// Approved by a teacher.
    Published,
}

/// One option of a matching pool (A–H), shared by the section's items.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PoolOption {
    /// The letter the items answer with.
    pub key: String,
    /// The option's text.
    pub text: String,
    /// Asset id of a picture shown with the option.
    #[serde(default)]
    pub image: Option<String>,
}

/// What every item of a section refers to: a text, a recording, pictures or
/// a pool of options.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stimulus {
    /// A passage to read.
    PassageText {
        /// The passage; line breaks are kept.
        text: String,
        /// Asset ids of pictures shown with it.
        #[serde(default)]
        images: Vec<String>,
    },
    /// A recording. Consecutive sections with the same `asset_id` share it.
    AudioAsset {
        /// Asset id of the recording.
        asset_id: String,
        /// Asset id of the instructions clip played before it.
        #[serde(default)]
        preview_asset_id: Option<String>,
        /// Asset ids of pictures shown with it.
        #[serde(default)]
        images: Vec<String>,
    },
    /// Pictures only, such as a sign or a notice.
    ImageSet {
        /// Asset ids of the pictures.
        asset_ids: Vec<String>,
    },
    /// A passage with numbered gaps that the items fill.
    GappedText {
        /// The passage with its gap markers.
        text: String,
        /// Asset ids of pictures shown with it.
        #[serde(default)]
        images: Vec<String>,
    },
    /// Options (A–H) the section's matching items choose from.
    MatchingPool {
        /// An optional passage above the options.
        #[serde(default)]
        text: String,
        /// The options.
        options: Vec<PoolOption>,
        /// Each option fits at most one item (one option is left over).
        #[serde(default)]
        each_option_once: bool,
        /// Asset ids of pictures shown with it.
        #[serde(default)]
        images: Vec<String>,
    },
}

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

/// A question of a section, with its answer key.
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
    },
    /// Type the missing word or words.
    GapFill {
        /// The sentence or note with the gap.
        prompt: String,
        /// Answers that are correct.
        accepted: Vec<String>,
        /// Misspellings Cambridge also accepts.
        #[serde(default)]
        accepted_variants: Vec<String>,
    },
    /// Choose an option of the section's matching pool.
    Matching {
        /// The question.
        prompt: String,
        /// Key of the correct pool option.
        correct: String,
    },
    /// An item type the platform cannot show yet (writing, colouring and
    /// others); it is kept and shown as a placeholder. Only
    /// [`Item::parse`] makes it, never a file.
    Unsupported {
        /// The item type in the imported file, such as `open_writing`.
        name: String,
    },
}

/// Item types [`Item::parse`] reads; others become [`Item::Unsupported`].
const SUPPORTED_ITEMS: [&str; 3] = ["single_choice", "gap_fill", "matching"];

impl Item {
    /// Reads an item as imported (`exam_items.content`): a supported type is
    /// checked field by field, any other type becomes
    /// [`Item::Unsupported`].
    ///
    /// # Errors
    ///
    /// Fails when the item has no `item_type`, or a supported item lacks a
    /// field or has one of the wrong type.
    pub fn parse(content: &Value) -> Result<Self, serde_json::Error> {
        let name = content
            .get("item_type")
            .and_then(Value::as_str)
            .ok_or_else(|| serde::de::Error::missing_field("item_type"))?;
        if SUPPORTED_ITEMS.contains(&name) {
            Self::deserialize(content)
        } else {
            Ok(Self::Unsupported {
                name: name.to_owned(),
            })
        }
    }
}

/// Reads a text column into an enum through its serde name, so the names
/// are written once (on the enum).
///
/// # Errors
///
/// Fails when the text is not a name of `T`.
pub fn from_text<T: DeserializeOwned>(text: &str) -> Result<T, serde_json::Error> {
    T::deserialize(Value::String(text.to_owned()))
}

/// The serde name of an enum value, as stored in a text column.
///
/// # Errors
///
/// Fails when `value` does not serialize to a string.
pub fn to_text<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    match serde_json::to_value(value)? {
        Value::String(text) => Ok(text),
        other => Err(serde::ser::Error::custom(format!(
            "expected a string, got {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::{Item, Level, Status, from_text, to_text};
    use serde_json::json;

    #[test]
    fn levels_keep_the_names_of_the_file() -> Result<(), serde_json::Error> {
        assert_eq!(to_text(&Level::PreA1Starters)?, "PRE_A1_STARTERS");
        assert_eq!(to_text(&Level::Iq)?, "IQ");
        assert_eq!(from_text::<Level>("B1_PRELIMINARY")?, Level::B1Preliminary);
        assert_eq!(from_text::<Status>("draft")?, Status::Draft);
        assert!(from_text::<Level>("B1").is_err());
        Ok(())
    }

    #[test]
    fn an_unknown_item_type_is_kept_as_unsupported() -> Result<(), serde_json::Error> {
        let writing = json!({ "item_type": "open_writing", "prompt": "Write.", "rubric": "…" });
        assert!(
            matches!(Item::parse(&writing)?, Item::Unsupported { name } if name == "open_writing")
        );
        Ok(())
    }

    #[test]
    fn a_supported_item_is_checked() {
        let broken = json!({ "item_type": "matching", "prompt": "Who?" });
        assert!(Item::parse(&broken).is_err());
        assert!(Item::parse(&json!({ "prompt": "No type" })).is_err());
    }

    #[test]
    fn extra_fields_of_the_file_are_ignored() -> Result<(), serde_json::Error> {
        let item = json!({
            "item_type": "gap_fill", "id": "q1", "prompt": "I ___ here.",
            "accepted": ["live"], "spelling": "exact", "points": 2
        });
        assert!(matches!(Item::parse(&item)?, Item::GapFill { .. }));
        Ok(())
    }
}
