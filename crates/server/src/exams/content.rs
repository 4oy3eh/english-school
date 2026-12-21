//! The content of an exam as the server reads it: levels, papers and the
//! stimulus of a section; the items are in [`super::item`]. The same types
//! check an imported file and describe the API, so the page and the
//! importer cannot disagree.
//!
//! The file format is the export of the previous Python version
//! (`contracts/content.py` there). Fields the server does not use yet are
//! ignored here but kept in the database (`exam_sections.stimulus`).

use std::num::NonZeroU8;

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

/// The skill a section's marks are reported under, when it is not its
/// paper: B2–C2 Reading and Use of English parts 2–4 are in the Reading
/// paper but reported as Use of English.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportedSkill {
    /// Reading.
    Reading,
    /// Use of English.
    UseOfEnglish,
    /// Listening.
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

/// Where a content version of an exam stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum VersionState {
    /// Being edited; at most one per exam.
    Draft,
    /// What students get; at most one per exam.
    Published,
    /// Was published; kept unchanged because answers point to its items.
    Retired,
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

/// The recording of a listening matching part (C1 and C2 Listening Part
/// 4: two tasks over one recording).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Recording {
    /// Asset id of the recording. Consecutive sections with the same one
    /// share it.
    pub asset_id: String,
    /// Asset id of the instructions clip played before it.
    #[serde(default)]
    pub preview_asset_id: Option<String>,
    /// How many times a student may start it.
    #[serde(default = "one_play")]
    #[schema(value_type = u8, minimum = 1, required = true)]
    pub plays: NonZeroU8,
    /// No pause, no seeking, plays counted; unlocked, the student plays it
    /// freely.
    #[serde(default = "locked")]
    #[schema(required = true)]
    pub locked: bool,
}

/// One play: a Cambridge recording already holds both hearings ("Now
/// listen again"), so one play of the file is the exam's "twice".
const fn one_play() -> NonZeroU8 {
    NonZeroU8::MIN
}

/// A recording is locked unless the exam says otherwise.
const fn locked() -> bool {
    true
}

/// How a section's recording plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playback<'stimulus> {
    /// Asset id of the recording.
    pub asset_id: &'stimulus str,
    /// How many times a student may start it.
    pub plays: NonZeroU8,
    /// No pause, no seeking, plays counted.
    pub locked: bool,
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
        /// How many times a student may start it.
        #[serde(default = "one_play")]
        #[schema(value_type = u8, minimum = 1, required = true)]
        plays: NonZeroU8,
        /// No pause, no seeking, plays counted; unlocked, the student
        /// plays it freely (Young Learners' Task 4).
        #[serde(default = "locked")]
        #[schema(required = true)]
        locked: bool,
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
        #[schema(required = true)]
        each_option_once: bool,
        /// Asset ids of pictures shown with it.
        #[serde(default)]
        images: Vec<String>,
        /// The recording a listening matching part plays; none continues
        /// the recording of the section before.
        #[serde(default)]
        audio: Option<Recording>,
    },
}

impl Stimulus {
    /// Asset ids of the pictures and recordings it shows.
    #[must_use]
    pub fn assets(&self) -> Vec<&str> {
        let names: Vec<&String> =
            match self {
                Self::PassageText { images, .. } | Self::GappedText { images, .. } => {
                    images.iter().collect()
                }
                Self::AudioAsset {
                    asset_id,
                    preview_asset_id,
                    images,
                    ..
                } => images
                    .iter()
                    .chain([asset_id])
                    .chain(preview_asset_id)
                    .collect(),
                Self::ImageSet { asset_ids } => asset_ids.iter().collect(),
                Self::MatchingPool {
                    options,
                    images,
                    audio,
                    ..
                } => images
                    .iter()
                    .chain(options.iter().filter_map(|option| option.image.as_ref()))
                    .chain(audio.iter().flat_map(|audio| {
                        [&audio.asset_id].into_iter().chain(&audio.preview_asset_id)
                    }))
                    .collect(),
            };
        names.into_iter().map(String::as_str).collect()
    }

    /// The recording the section plays and how, if any.
    #[must_use]
    pub fn playback(&self) -> Option<Playback<'_>> {
        match self {
            Self::AudioAsset {
                asset_id,
                plays,
                locked,
                ..
            } => Some(Playback {
                asset_id,
                plays: *plays,
                locked: *locked,
            }),
            Self::MatchingPool {
                audio: Some(audio), ..
            } => Some(Playback {
                asset_id: &audio.asset_id,
                plays: audio.plays,
                locked: audio.locked,
            }),
            _ => None,
        }
    }

    /// Whether the items under it keep their order: a passage, a gapped
    /// text, a recording, pictures or a pool number the items in its own
    /// order. Only an empty passage (a section of standalone questions)
    /// leaves the order free, as in the old version.
    #[must_use]
    pub fn fixes_item_order(&self) -> bool {
        match self {
            Self::PassageText { text, images } | Self::GappedText { text, images } => {
                !text.trim().is_empty() || !images.is_empty()
            }
            Self::AudioAsset { .. } | Self::ImageSet { .. } | Self::MatchingPool { .. } => true,
        }
    }

    /// Keys of the matching pool's options; empty for other stimuli.
    #[must_use]
    pub fn pool_keys(&self) -> Vec<&str> {
        match self {
            Self::MatchingPool { options, .. } => {
                options.iter().map(|option| option.key.as_str()).collect()
            }
            _ => Vec::new(),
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
    use super::{Level, Status, Stimulus, from_text, to_text};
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
    fn a_pool_with_a_recording_plays_it() -> Result<(), serde_json::Error> {
        let pool: Stimulus = serde_json::from_value(json!({
            "kind": "matching_pool",
            "options": [{ "key": "A", "text": "a", "image": "a.png" }, { "key": "B", "text": "b" }],
            "audio": { "kind": "audio_asset", "asset_id": "part4.mp3", "plays": 1,
                       "preview_asset_id": "intro.mp3" }
        }))?;
        let playback = pool
            .playback()
            .map(|playback| (playback.asset_id, playback.plays.get()));
        assert_eq!(playback, Some(("part4.mp3", 1)));
        assert_eq!(pool.assets(), ["a.png", "part4.mp3", "intro.mp3"]);
        assert_eq!(pool.pool_keys(), ["A", "B"]);
        assert!(pool.fixes_item_order());
        Ok(())
    }

    #[test]
    fn a_recording_plays_once_locked_unless_it_says_otherwise() -> Result<(), serde_json::Error> {
        let playback = |stimulus| {
            serde_json::from_value::<Stimulus>(stimulus).map(|stimulus| {
                stimulus
                    .playback()
                    .map(|playback| (playback.plays.get(), playback.locked))
            })
        };
        let talk = json!({ "kind": "audio_asset", "asset_id": "talk.mp3" });
        assert_eq!(playback(talk)?, Some((1, true)));
        let free =
            json!({ "kind": "audio_asset", "asset_id": "a.mp3", "plays": 2, "locked": false });
        assert_eq!(playback(free)?, Some((2, false)));
        assert_eq!(
            playback(json!({ "kind": "passage_text", "text": "Read." }))?,
            None
        );
        let never = json!({ "kind": "audio_asset", "asset_id": "a.mp3", "plays": 0 });
        assert!(serde_json::from_value::<Stimulus>(never).is_err());
        Ok(())
    }

    #[test]
    fn only_standalone_questions_change_order() -> Result<(), serde_json::Error> {
        let order = |stimulus| {
            serde_json::from_value::<Stimulus>(stimulus).map(|stimulus| stimulus.fixes_item_order())
        };
        assert!(!order(json!({ "kind": "passage_text", "text": "  " }))?);
        assert!(order(json!({ "kind": "passage_text", "text": "Read." }))?);
        assert!(order(
            json!({ "kind": "gapped_text", "text": "", "images": ["a.png"] })
        )?);
        assert!(order(json!({ "kind": "image_set", "asset_ids": [] }))?);
        Ok(())
    }
}
