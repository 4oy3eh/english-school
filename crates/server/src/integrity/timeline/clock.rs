//! The attempt's clock: each page's events placed by the earliest arrival,
//! the part on screen at a moment, the stays on each part and the time
//! away within a span; and times in the PC's local time for the answers.

use std::collections::HashMap;

use serde::Serializer;
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use super::super::{
    events::{InputStats, Kind},
    read::RecordedEvent,
};

/// Longest part of a User-Agent kept in a page load's detail, as
/// `review.py` prints it.
const AGENT_CHARS: usize = 70;

/// Characters of a device id kept in a page load's detail.
const DEVICE_CHARS: usize = 8;

/// One event on the attempt's clock.
#[derive(Clone, Debug)]
pub struct Placed {
    /// When, in milliseconds since the epoch.
    pub at: i64,
    /// What happened.
    pub kind: Kind,
    /// The item it concerns.
    pub item_id: Option<i64>,
    /// Characters of a paste or an insert.
    pub chars: Option<i32>,
    /// An insert: whether a script made it.
    pub scripted: Option<bool>,
    /// A refused paste: its text, as the student pasted it (unfenced).
    pub refused_text: Option<String>,
    /// A page load: the device id and the browser; a device's info: the
    /// device id and its screen; an insert, or a keyboard's paste of the
    /// test's own text: its input type; else empty.
    pub detail: String,
    /// How the text of the item's field arrived (`input_stats`).
    pub stats: Option<InputStats>,
    /// The page load it happened on.
    pub page: String,
    /// A move: the part shown, none for the review; paragraphs: their part.
    pub section_id: Option<i64>,
    /// Paragraphs on screen: the first and the last, from 0.
    pub paras: Option<(i16, i16)>,
    /// A translation: the language translated into, when the page told it.
    pub translated_to: Option<String>,
    /// A translation: what showed it (`class`, `lang`, `font`,
    /// `sentinel`, comma separated).
    pub detected_by: Option<String>,
}

/// What a page shows at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Before any move (`?` in `review.py`).
    Unknown,
    /// A page load, before its own move.
    Loading,
    /// The review screen.
    Review,
    /// A part, by section.
    Part(i64),
}

/// Puts each page's events on one clock and sorts them by time.
///
/// A page's clock (`page_ms`) is exact between its events; its start is
/// placed at the earliest arrival on the server minus its `page_ms`, so a
/// slow network never stretches the gaps (`place_events` of `review.py`).
#[must_use]
pub fn place(events: &[RecordedEvent]) -> Vec<Placed> {
    let mut anchors: HashMap<&str, i64> = HashMap::new();
    for event in events {
        let start = event.received_ms - event.page_ms;
        let anchor = anchors.entry(event.page.as_str()).or_insert(start);
        *anchor = (*anchor).min(start);
    }
    let mut placed: Vec<Placed> = (events.iter())
        .map(|event| {
            let anchor = anchors.get(event.page.as_str()).copied().unwrap_or(0);
            Placed {
                at: anchor + event.page_ms,
                kind: event.kind,
                item_id: event.item_id,
                chars: event.chars,
                scripted: event.scripted,
                refused_text: event.refused_text.clone(),
                detail: detail(event),
                stats: event.input_stats,
                page: event.page.clone(),
                section_id: event.section_id,
                paras: event.para_from.zip(event.para_to),
                translated_to: event.translated_to.clone(),
                detected_by: event.detected_by.clone(),
            }
        })
        .collect();
    placed.sort_by_key(|event| event.at);
    placed
}

/// A page load's device and browser, a device's id and screen, else an
/// insert's or a paste's input type.
fn detail(event: &RecordedEvent) -> String {
    let device: String = (event.device.as_deref().unwrap_or_default())
        .chars()
        .take(DEVICE_CHARS)
        .collect();
    if event.kind == Kind::DeviceInfo {
        let size = (event.screen_w.zip(event.screen_h)).zip(event.dpr_pct);
        let size = size.map(|((width, height), ratio)| (width, height, ratio));
        let screen = screen_text(size, event.model.as_deref());
        return format!("{device} {screen}").trim().to_owned();
    }
    let agent: String = (event.user_agent.as_deref().unwrap_or_default())
        .chars()
        .take(AGENT_CHARS)
        .collect();
    let joined = format!("{device} {agent}").trim().to_owned();
    if joined.is_empty() {
        event.input_type.clone().unwrap_or_default()
    } else {
        joined
    }
}

/// A device's screen in words, `412x915 @2.63 Pixel 7`, or
/// `no device info` (`device_text` of `review.py`).
#[must_use]
pub fn screen_text(screen: Option<(i32, i32, i16)>, model: Option<&str>) -> String {
    let Some((width, height, ratio)) = screen else {
        return "no device info".to_owned();
    };
    let model = model.filter(|model| !model.is_empty());
    let ratio = f64::from(ratio) / 100.0;
    format!(
        "{width}x{height} @{ratio} {}",
        model.unwrap_or("(model not told)")
    )
}

/// What was on screen at `at`, by the last move or page load before it
/// (`part_at` of `review.py`).
#[must_use]
pub fn screen_at(events: &[Placed], at: i64) -> Screen {
    let mut shown = Screen::Unknown;
    for event in events.iter().take_while(|event| event.at <= at) {
        match event.kind {
            Kind::Part => shown = event.section_id.map_or(Screen::Review, Screen::Part),
            Kind::PageLoad => shown = Screen::Loading,
            _ => {}
        }
    }
    shown
}

/// Every stay on a part or the review: (section or none, start, end). A
/// stay ends at the next move of its page, else at the page's last event
/// (`visits` of `review.py`).
#[must_use]
pub fn visits(events: &[Placed]) -> Vec<(Option<i64>, i64, i64)> {
    let mut last_of_page: HashMap<&str, i64> = HashMap::new();
    for event in events {
        last_of_page.insert(event.page.as_str(), event.at);
    }
    let mut stays = Vec::new();
    for (index, event) in events.iter().enumerate() {
        if event.kind != Kind::Part {
            continue;
        }
        let following = (events.iter().skip(index + 1))
            .find(|later| later.page == event.page && later.kind == Kind::Part);
        let end = following.map_or_else(
            || {
                last_of_page
                    .get(event.page.as_str())
                    .copied()
                    .unwrap_or(event.at)
            },
            |later| later.at,
        );
        stays.push((event.section_id, event.at, end));
    }
    stays
}

/// Milliseconds of `start`..`end` when no page of the test was visible and
/// focused (`away_between` of `review.py`).
///
/// Each page is away while hidden or blurred; the student is away while
/// every open page is. A page load forgets the pages before it (a reload
/// closed them); one of them that sends an event again, a second tab, is
/// counted from that event on.
#[must_use]
pub fn away_between(events: &[Placed], start: i64, end: i64) -> i64 {
    let overlap = |begin: i64, until: i64| (until.min(end) - begin.max(start)).max(0);
    let mut pages: HashMap<&str, (bool, bool)> = HashMap::new();
    let mut total = 0;
    let mut since: Option<i64> = None;
    for event in events {
        if event.kind == Kind::PageLoad {
            pages.clear();
        }
        let page = pages.entry(event.page.as_str()).or_insert((false, false));
        match event.kind {
            Kind::Hidden => page.0 = true,
            Kind::Visible => page.0 = false,
            Kind::Blur => page.1 = true,
            Kind::Focus => page.1 = false,
            _ => {}
        }
        let present = pages.values().any(|(hidden, blurred)| !(hidden | blurred));
        match since {
            None if !present => since = Some(event.at),
            Some(began) if present => {
                total += overlap(began, event.at);
                since = None;
            }
            _ => {}
        }
    }
    total + since.map_or(0, |began| overlap(began, end))
}

/// The PC's offset from UTC at `ms`; UTC when it cannot be read.
fn offset_at(ms: i64) -> Option<(OffsetDateTime, UtcOffset)> {
    let utc = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()?;
    let offset = UtcOffset::local_offset_at(utc).unwrap_or(UtcOffset::UTC);
    Some((utc.to_offset(offset), offset))
}

/// `ms` since the epoch as the PC's local time of day, `14:05:07`.
#[must_use]
pub fn local_clock(ms: i64) -> String {
    offset_at(ms).map_or_else(
        || format!("{ms} ms"),
        |(at, _)| format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second()),
    )
}

/// Serializes milliseconds since the epoch as [`local_clock`].
///
/// # Errors
///
/// The serializer's own.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `serialize_with` passes the field by reference"
)]
pub fn clock_field<S: Serializer>(ms: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&local_clock(*ms))
}

/// Serializes optional milliseconds since the epoch as [`local_clock`].
///
/// # Errors
///
/// The serializer's own.
#[expect(
    clippy::ref_option,
    reason = "serde's `serialize_with` passes the field by reference"
)]
pub fn clock_option<S: Serializer>(ms: &Option<i64>, serializer: S) -> Result<S::Ok, S::Error> {
    match ms {
        Some(ms) => serializer.serialize_str(&local_clock(*ms)),
        None => serializer.serialize_none(),
    }
}

/// The local day and offset of `ms`, `2026-12-27 +02:00`: the day the
/// clock times of an answer are on.
#[must_use]
pub fn local_day(ms: i64) -> String {
    offset_at(ms).map_or_else(String::new, |(at, offset)| {
        let (hours, minutes, _) = offset.as_hms();
        let sign = if offset.is_negative() { '-' } else { '+' };
        format!(
            "{:04}-{:02}-{:02} {sign}{:02}:{:02}",
            at.year(),
            u8::from(at.month()),
            at.day(),
            hours.unsigned_abs(),
            minutes.unsigned_abs()
        )
    })
}

/// The local time of day `clock` (`10:41:05` or `10:41`) on the local day
/// of `day_of`, in milliseconds since the epoch; none when it does not
/// read (`local_moment` of `review.py`).
#[must_use]
pub fn local_moment(day_of: i64, clock: &str) -> Option<i64> {
    let (day, offset) = offset_at(day_of).map(|(at, offset)| (at.date(), offset))?;
    let time = clock_time(clock)?;
    moment(day, time, offset)
}

/// `10:41:05` or `10:41` as a time of day.
fn clock_time(clock: &str) -> Option<Time> {
    let mut fields = clock.trim().split(':').map(str::parse::<u8>);
    let hour = fields.next()?.ok()?;
    let minute = fields.next()?.ok()?;
    let second = fields.next().transpose().ok()?.unwrap_or(0);
    if fields.next().is_some() {
        return None;
    }
    Time::from_hms(hour, minute, second).ok()
}

/// `time` on `day` at `offset`, in milliseconds since the epoch.
fn moment(day: Date, time: Time, offset: UtcOffset) -> Option<i64> {
    let nanos = PrimitiveDateTime::new(day, time)
        .assume_offset(offset)
        .unix_timestamp_nanos();
    i64::try_from(nanos / 1_000_000).ok()
}
