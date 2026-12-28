//! The events a runner page sends and the checks of a batch: pure, so the
//! rules of what an event may carry are tested without a database
//! (`events_tests.rs`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Most events in one batch.
pub const MAX_BATCH: usize = 200;

/// Most events kept for one attempt: a page that went wrong cannot fill
/// the database.
pub const MAX_PER_ATTEMPT: i64 = 20_000;

/// Most view events (moves between parts, questions opened, paragraphs on
/// screen) kept for one
/// attempt; past it they are skipped and the rest of the batch is kept, so
/// they never crowd out the events the rules read.
pub const MAX_VIEWS_PER_ATTEMPT: i64 = 8_000;

/// The latest `page_ms` taken: two days after the page opened.
const MAX_PAGE_MS: i64 = 48 * 60 * 60 * 1000;

/// Longest input type kept.
const MAX_INPUT_TYPE: usize = 48;

/// Most characters counted in one paste or insert (a whole essay fits).
const MAX_CHARS: i32 = 1_000_000;

/// Most code points of a refused paste's text kept: the page sends its
/// first ones, `chars` keeps the whole length (`docs/DECISIONS.md`, "The
/// text of a refused paste").
pub const MAX_REFUSED_TEXT: usize = 4_000;

/// Longest device model kept, in characters.
const MAX_MODEL: usize = 64;

/// Largest screen side taken, in CSS pixels.
const MAX_SCREEN: i32 = 10_000;

/// The pixel ratios taken, in percent.
const DPR_PCT: std::ops::RangeInclusive<i16> = 50..=800;

/// The paragraph numbers taken, from 0.
const PARAGRAPHS: std::ops::RangeInclusive<i16> = 0..=999;

/// Longest language tag taken (BCP 47 allows 35 characters).
const MAX_LANG: usize = 35;

/// The ways a page translation is seen, as `detected_by` names them.
pub const TRANSLATION_SIGNS: [&str; 4] = ["class", "lang", "font", "sentinel"];

/// What the page recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, ToSchema, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The runner page opened (a reload too).
    PageLoad,
    /// The page stopped being visible: another tab or app.
    Hidden,
    /// The page is visible again.
    Visible,
    /// The window lost focus while the page stayed visible.
    Blur,
    /// The window has focus again.
    Focus,
    /// The student changed an item's answer.
    Answer,
    /// Text copied inside the test was pasted (allowed), or a keyboard
    /// put in at once text that is on the page already (`input_type`): the
    /// student's own, never text that came in without typing.
    Paste,
    /// A paste or drop of text from outside the test, refused.
    PasteBlocked,
    /// Text came into an item without typing (not a paste).
    Insert,
    /// A part is on screen (`section_id`), or the review (none).
    Part,
    /// The student opened a question: a field or a button of it took the
    /// focus, or its gap's chooser opened.
    Open,
    /// This browser's screen and model, once per browser.
    DeviceInfo,
    /// Paragraphs of a part's long text on screen (`section_id`,
    /// `para_from` to `para_to`).
    Para,
    /// How the text of an item's field arrived since the last such event
    /// of its page: inputs of one character, of a word, of a phrase, and
    /// replacements (`input_stats`).
    InputStats,
    /// The browser started translating the page (`detected_by`, and
    /// `translated_to` when the page tells it).
    Translated,
    /// The page is back in its own language.
    Untranslated,
}

/// The view kinds: where the student was. They have their own budget
/// ([`MAX_VIEWS_PER_ATTEMPT`]).
pub const VIEW_KINDS: [Kind; 3] = [Kind::Part, Kind::Open, Kind::Para];

/// The kinds no rule reads: where the student was, on which device, and
/// how the text arrived, and whether the page was translated (the
/// integrity review reads that).
pub const NOT_FOR_RULES: [Kind; 7] = [
    Kind::Part,
    Kind::Open,
    Kind::DeviceInfo,
    Kind::Para,
    Kind::InputStats,
    Kind::Translated,
    Kind::Untranslated,
];

impl Kind {
    /// Whether it is a view kind (its own budget).
    #[must_use]
    pub fn is_view(self) -> bool {
        VIEW_KINDS.contains(&self)
    }

    /// Whether it sums something up rather than marks a moment: a
    /// device's info, how a field's text arrived. A window of the
    /// behaviour timeline leaves them out.
    #[must_use]
    pub const fn is_summary(self) -> bool {
        matches!(self, Self::DeviceInfo | Self::InputStats)
    }

    /// Whether a rule reads it.
    #[must_use]
    pub fn for_rules(self) -> bool {
        !NOT_FOR_RULES.contains(&self)
    }
}

/// How the text of one field arrived, counted by the page between two
/// `input_stats` events: each input that added text, by how many
/// characters it added at once (`docs/DECISIONS.md`, "How the text
/// arrived"). An input of one character adds one, so its characters are
/// its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InputStats {
    /// Inputs that added one character: typed letter by letter.
    pub typed: i32,
    /// Inputs that added 2 to 11 characters at once: a word from the
    /// keyboard's suggestions, swipe typing, a short dictation.
    pub words: i32,
    /// The characters the `words` inputs added.
    pub word_chars: i32,
    /// Inputs that added 12 or more characters at once: dictation, a
    /// phrase from the keyboard.
    pub phrases: i32,
    /// The characters the `phrases` inputs added.
    pub phrase_chars: i32,
    /// Replacements: `insertReplacementText` (autocorrect, a spelling
    /// suggestion) or a word being composed that became another word.
    pub replaced: i32,
    /// The characters of the replacing words.
    pub replaced_chars: i32,
}

impl InputStats {
    /// The numbers in the order the database keeps them (`integer[]`).
    #[must_use]
    pub const fn to_array(self) -> [i32; 7] {
        [
            self.typed,
            self.words,
            self.word_chars,
            self.phrases,
            self.phrase_chars,
            self.replaced,
            self.replaced_chars,
        ]
    }

    /// The counts read back from the database's order; `None` for an array
    /// of another length.
    #[must_use]
    pub fn from_slice(numbers: &[i32]) -> Option<Self> {
        let [
            typed,
            words,
            word_chars,
            phrases,
            phrase_chars,
            replaced,
            replaced_chars,
        ] = *numbers
        else {
            return None;
        };
        Some(Self {
            typed,
            words,
            word_chars,
            phrases,
            phrase_chars,
            replaced,
            replaced_chars,
        })
    }

    /// Whether the counts are possible: none negative or past
    /// [`MAX_CHARS`], at least one input, a word's 2 to 11 characters and a
    /// phrase's 12 or more.
    fn is_valid(self) -> bool {
        let in_range = self
            .to_array()
            .iter()
            .all(|number| (0..=MAX_CHARS).contains(number));
        let words = i64::from(self.words);
        let word_chars = i64::from(self.word_chars);
        in_range
            && self.typed + self.words + self.phrases + self.replaced > 0
            && (2 * words..=11 * words).contains(&word_chars)
            && i64::from(self.phrase_chars) >= 12 * i64::from(self.phrases)
            && (self.phrases > 0 || self.phrase_chars == 0)
            && (self.replaced > 0 || self.replaced_chars == 0)
    }
}

/// One event as the page sends it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EventInput {
    /// The event's number on its page, from 0.
    pub seq: i32,
    /// What happened.
    pub kind: Kind,
    /// When, in milliseconds since the page opened (its monotonic clock).
    pub page_ms: i64,
    /// `answer`, `insert`, `open` (and `paste`, `paste_blocked` in an
    /// answer): the item.
    pub item_id: Option<i64>,
    /// `paste`, `paste_blocked`, `insert`: how many characters.
    pub chars: Option<i32>,
    /// `paste_blocked`: the refused text, its first 4000 code points; no
    /// NUL character.
    pub refused_text: Option<String>,
    /// `insert` (and `paste` or `paste_blocked` of the keyboard's text):
    /// the browser's input type.
    pub input_type: Option<String>,
    /// `insert` (and `paste` or `paste_blocked` of the keyboard's text):
    /// whether a script made the input.
    pub scripted: Option<bool>,
    /// `page_load`, `device_info`: the browser's id kept in its storage.
    pub device: Option<String>,
    /// `part`: the part on screen, absent for the review; `para`: the part
    /// whose text it is.
    pub section_id: Option<i64>,
    /// `device_info`: the device's model, when the browser tells it.
    pub model: Option<String>,
    /// `device_info`: the screen's width in CSS pixels.
    pub screen_w: Option<i32>,
    /// `device_info`: the screen's height in CSS pixels.
    pub screen_h: Option<i32>,
    /// `device_info`: the device's pixel ratio, in percent.
    pub dpr_pct: Option<i16>,
    /// `para`: the first paragraph on screen, from 0.
    pub para_from: Option<i16>,
    /// `para`: the last paragraph on screen, from 0.
    pub para_to: Option<i16>,
    /// `input_stats`: how the text of `item_id`'s field arrived.
    pub input_stats: Option<InputStats>,
    /// `translated`: the language the page was translated into, when the
    /// translator wrote it into `<html lang>`.
    pub translated_to: Option<String>,
    /// `translated`: what showed it, comma separated, each once, from
    /// `class`, `lang`, `font` and `sentinel`.
    pub detected_by: Option<String>,
}

/// Events of one page load.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    /// The page load's random id.
    pub page: String,
    /// Its events, at most 200.
    pub events: Vec<EventInput>,
}

/// Why a batch is refused (`422`), for the log.
#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The page id is not 8–64 letters, digits or dashes.
    Page,
    /// No events, or more than [`MAX_BATCH`].
    Size,
    /// The event at this index breaks the rules of its kind.
    Event(usize),
}

/// Whether `id` is 8–64 ASCII letters, digits or dashes (a page or device
/// id).
fn is_id(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Whether a kind needs an optional field, may have it, or must not.
#[derive(Clone, Copy)]
enum Need {
    /// Must be absent.
    Absent,
    /// May be there.
    Optional,
    /// Must be there.
    Required,
}

impl Need {
    /// Whether a field that is `present` or not meets the need.
    const fn met(self, present: bool) -> bool {
        match self {
            Self::Absent => !present,
            Self::Optional => true,
            Self::Required => present,
        }
    }
}

/// Which optional fields an event of a kind needs.
struct Fields {
    /// `item_id`.
    item: Need,
    /// `section_id`.
    section: Need,
    /// `chars`.
    chars: Need,
    /// `input_type` and `scripted`.
    input: Need,
    /// `device`.
    device: Need,
    /// `screen_w`, `screen_h` and `dpr_pct` (with `model` optional).
    screen: Need,
    /// `para_from` and `para_to`.
    para: Need,
    /// `refused_text`.
    text: Need,
    /// `input_stats`.
    stats: Need,
    /// `detected_by` (with `translated_to` optional).
    translation: Need,
}

/// No optional field.
const NOTHING: Fields = Fields {
    item: Need::Absent,
    section: Need::Absent,
    chars: Need::Absent,
    input: Need::Absent,
    device: Need::Absent,
    screen: Need::Absent,
    para: Need::Absent,
    text: Need::Absent,
    stats: Need::Absent,
    translation: Need::Absent,
};

/// The fields of a `translated`: what showed it, the language optional.
const TRANSLATED: Fields = Fields {
    translation: Need::Required,
    ..NOTHING
};

/// The fields of a `paste`: the item optional, the characters, and the
/// input type of a keyboard's text optional.
const PASTE: Fields = Fields {
    item: Need::Optional,
    chars: Need::Required,
    input: Need::Optional,
    ..NOTHING
};

/// The fields of `kind`.
const fn fields_of(kind: Kind) -> Fields {
    use Need::{Optional, Required};
    match kind {
        Kind::PageLoad => Fields {
            device: Required,
            ..NOTHING
        },
        Kind::Hidden | Kind::Visible | Kind::Blur | Kind::Focus | Kind::Untranslated => NOTHING,
        Kind::Answer | Kind::Open => Fields {
            item: Required,
            ..NOTHING
        },
        Kind::Paste => PASTE,
        Kind::PasteBlocked => Fields {
            text: Optional,
            ..PASTE
        },
        Kind::Insert => Fields {
            item: Required,
            chars: Required,
            input: Required,
            ..NOTHING
        },
        Kind::Part => Fields {
            section: Optional,
            ..NOTHING
        },
        Kind::DeviceInfo => Fields {
            device: Required,
            screen: Required,
            ..NOTHING
        },
        Kind::Para => Fields {
            section: Required,
            para: Required,
            ..NOTHING
        },
        Kind::InputStats => Fields {
            item: Required,
            stats: Required,
            ..NOTHING
        },
        Kind::Translated => TRANSLATED,
    }
}

/// Whether the input type and `scripted` of `event` meet `need`, in range.
fn input_ok(event: &EventInput, need: Need) -> bool {
    match (&event.input_type, event.scripted) {
        (Some(input_type), Some(_)) => need.met(true) && input_type.len() <= MAX_INPUT_TYPE,
        (None, None) => need.met(false),
        _ => false,
    }
}

/// Whether the screen, pixel ratio and model of `event` meet `need`, in
/// range: the three numbers together, the model only with them.
fn screen_ok(event: &EventInput, need: Need) -> bool {
    let side = |value: i32| (1..=MAX_SCREEN).contains(&value);
    match (event.screen_w, event.screen_h, event.dpr_pct) {
        (Some(width), Some(height), Some(dpr)) => {
            need.met(true)
                && side(width)
                && side(height)
                && DPR_PCT.contains(&dpr)
                && (event.model.as_deref())
                    .is_none_or(|model| (1..=MAX_MODEL).contains(&model.chars().count()))
        }
        (None, None, None) => need.met(false) && event.model.is_none(),
        _ => false,
    }
}

/// Whether the paragraphs of `event` meet `need`: both or neither, in
/// range, the first not after the last.
fn para_ok(event: &EventInput, need: Need) -> bool {
    match (event.para_from, event.para_to) {
        (Some(from), Some(to)) => {
            need.met(true) && PARAGRAPHS.contains(&from) && PARAGRAPHS.contains(&to) && from <= to
        }
        (None, None) => need.met(false),
        _ => false,
    }
}

/// Whether the refused text of `event` meets `need`: 1 to
/// [`MAX_REFUSED_TEXT`] code points, without NUL (the database's text
/// cannot hold it).
fn text_ok(event: &EventInput, need: Need) -> bool {
    need.met(event.refused_text.is_some())
        && event.refused_text.as_deref().is_none_or(|text| {
            (1..=MAX_REFUSED_TEXT).contains(&text.chars().count()) && !text.contains('\0')
        })
}

/// Whether `lang` looks like a language tag: 1–35 ASCII letters, digits
/// or dashes.
fn is_lang(lang: &str) -> bool {
    (1..=MAX_LANG).contains(&lang.len())
        && lang
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Whether the translation fields of `event` meet `need`: the signs known
/// and each named once, the language a tag and only with the signs.
fn translation_ok(event: &EventInput, need: Need) -> bool {
    match &event.detected_by {
        Some(signs) => {
            let named: Vec<&str> = signs.split(',').collect();
            let known = named.iter().all(|sign| TRANSLATION_SIGNS.contains(sign));
            let once = (named.iter().enumerate()).all(|(index, sign)| {
                !named
                    .get(..index)
                    .is_some_and(|before| before.contains(sign))
            });
            need.met(true) && known && once && event.translated_to.as_deref().is_none_or(is_lang)
        }
        None => need.met(false) && event.translated_to.is_none(),
    }
}

/// Whether `event` carries what its kind needs and nothing else, in range.
fn is_valid(event: &EventInput) -> bool {
    let fields = fields_of(event.kind);
    let chars_ok = fields.chars.met(event.chars.is_some())
        && event
            .chars
            .is_none_or(|chars| (0..=MAX_CHARS).contains(&chars));
    let device_ok =
        fields.device.met(event.device.is_some()) && event.device.as_deref().is_none_or(is_id);
    event.seq >= 0
        && (0..=MAX_PAGE_MS).contains(&event.page_ms)
        && fields.item.met(event.item_id.is_some())
        && fields.section.met(event.section_id.is_some())
        && chars_ok
        && input_ok(event, fields.input)
        && device_ok
        && screen_ok(event, fields.screen)
        && para_ok(event, fields.para)
        && text_ok(event, fields.text)
        && fields.stats.met(event.input_stats.is_some())
        && event.input_stats.is_none_or(InputStats::is_valid)
        && translation_ok(event, fields.translation)
}

/// The events of a batch to keep when the attempt already holds
/// `held_views` view events: every event the rules read, and the view
/// events in order while they fit in [`MAX_VIEWS_PER_ATTEMPT`].
#[must_use]
pub fn within_view_budget(events: &[EventInput], held_views: i64) -> Vec<&EventInput> {
    let mut room = (MAX_VIEWS_PER_ATTEMPT - held_views).max(0);
    events
        .iter()
        .filter(|event| {
            if !event.kind.is_view() {
                return true;
            }
            room -= 1;
            room >= 0
        })
        .collect()
}

/// Checks a batch: its page id, its size and every event.
///
/// # Errors
///
/// The first rule the batch breaks.
pub fn validate(batch: &Batch) -> Result<(), Invalid> {
    if !is_id(&batch.page) {
        return Err(Invalid::Page);
    }
    if batch.events.is_empty() || batch.events.len() > MAX_BATCH {
        return Err(Invalid::Size);
    }
    match batch.events.iter().position(|event| !is_valid(event)) {
        Some(index) => Err(Invalid::Event(index)),
        None => Ok(()),
    }
}
