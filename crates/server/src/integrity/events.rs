//! The events a runner page sends and the checks of a batch: pure, so the
//! rules of what an event may carry are tested without a database
//! (`events_tests.rs`).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Most events in one batch.
pub const MAX_BATCH: usize = 200;

/// Most events kept for one attempt: a page that went wrong cannot fill
/// the database.
pub const MAX_PER_ATTEMPT: i64 = 20_000;

/// The latest `page_ms` taken: two days after the page opened.
const MAX_PAGE_MS: i64 = 48 * 60 * 60 * 1000;

/// Longest input type kept.
const MAX_INPUT_TYPE: usize = 48;

/// Most characters counted in one paste or insert (a whole essay fits).
const MAX_CHARS: i32 = 1_000_000;

/// What the page recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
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
    /// Text copied inside the test was pasted (allowed).
    Paste,
    /// A paste or drop of text from outside the test, refused.
    PasteBlocked,
    /// Text came into an item without typing (not a paste).
    Insert,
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
    /// `answer`, `insert` (and `paste`, `paste_blocked` in an answer): the
    /// item.
    pub item_id: Option<i64>,
    /// `paste`, `paste_blocked`, `insert`: how many characters.
    pub chars: Option<i32>,
    /// `insert`: the browser's input type.
    pub input_type: Option<String>,
    /// `insert`: whether a script made the input.
    pub scripted: Option<bool>,
    /// `page_load`: the browser's id kept in its storage.
    pub device: Option<String>,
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

/// Which optional fields an event of a kind must have; the rest must be
/// absent.
struct Fields {
    /// `item_id`: required (`Some(true)`), optional (`None`) or absent.
    item: Option<bool>,
    /// `chars`.
    chars: bool,
    /// `input_type` and `scripted`.
    input: bool,
    /// `device`.
    device: bool,
}

/// The fields of `kind`.
const fn fields_of(kind: Kind) -> Fields {
    let (item, chars, input, device) = match kind {
        Kind::PageLoad => (Some(false), false, false, true),
        Kind::Hidden | Kind::Visible | Kind::Blur | Kind::Focus => {
            (Some(false), false, false, false)
        }
        Kind::Answer => (Some(true), false, false, false),
        Kind::Paste | Kind::PasteBlocked => (None, true, false, false),
        Kind::Insert => (Some(true), true, true, false),
    };
    Fields {
        item,
        chars,
        input,
        device,
    }
}

/// Whether `event` carries what its kind needs and nothing else, in range.
fn is_valid(event: &EventInput) -> bool {
    let fields = fields_of(event.kind);
    let item_ok = fields
        .item
        .is_none_or(|required| required == event.item_id.is_some());
    let chars_ok = event.chars.map_or(!fields.chars, |chars| {
        fields.chars && (0..=MAX_CHARS).contains(&chars)
    });
    let input_ok = match (&event.input_type, event.scripted) {
        (Some(input_type), Some(_)) => fields.input && input_type.len() <= MAX_INPUT_TYPE,
        (None, None) => !fields.input,
        _ => false,
    };
    let device_ok = event
        .device
        .as_deref()
        .map_or(!fields.device, |device| fields.device && is_id(device));
    event.seq >= 0
        && (0..=MAX_PAGE_MS).contains(&event.page_ms)
        && item_ok
        && chars_ok
        && input_ok
        && device_ok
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
