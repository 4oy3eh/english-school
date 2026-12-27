//! `pace`: each read part's pace against the same part in the peers'
//! attempts, and the pace inversion (`report_pace` and its helpers in
//! `review.py`).
//!
//! An honest reader keeps about the same pace against the peers in every
//! part and slows down on long texts. Slower than the peers on the short
//! questions and much faster on the long texts, faster than a native
//! reader, is a pace inversion (owner, 2026-12-26): another reader or
//! process did the long parts. It does not say which.

use std::collections::{HashMap, HashSet};

use schemars::JsonSchema;
use serde::Serialize;

use super::{
    Data,
    clock::away_between,
    returns::FAST_WPM,
    seconds, tenth,
    text::{item_words, part_title, read_item, words},
};
use crate::integrity::events::Kind;

/// A part with a text of at least this many words is read as a whole
/// before its questions (`LONG_TEXT` of `review.py`).
const LONG_TEXT: usize = 100;

/// Share of a part's questions another part must have to be the same part
/// (`SAME_PART` of `review.py`).
const SAME_PART: f64 = 0.5;

/// Share of a long part's questions answered before its time counts
/// (`MOST_ANSWERED` of `review.py`).
const MOST_ANSWERED: f64 = 0.8;

/// Share of right answers before a part's speed counts as a sign
/// (`MOSTLY_RIGHT` of `review.py`).
const MOSTLY_RIGHT: f64 = 0.8;

/// This much slower than the peers on separate questions … (`SLOWER` of
/// `review.py`, set on the 33 attempts of the winter 2026 exam, where
/// honest students kept their ratio near 1).
const SLOWER: f64 = 1.3;

/// … and this much faster on long texts make an inversion (`FASTER`).
const FASTER: f64 = 0.7;

/// Separate questions answered before their median gap counts.
const LEAST_ANSWERS: usize = 3;

/// A read part: its title before any subtitle and its sections.
type ReadPart = (String, Vec<i64>);

/// Each read part's pace and the inversion.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Pace {
    /// Each read part (Listening and Writing left out).
    pub parts: Vec<PacePart>,
    /// The long texts, mostly right, read above 250 words a minute.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub faster_than_native: Vec<String>,
    /// The pace inversion, over every read part.
    pub inversion: Inversion,
}

/// One read part's pace.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PacePart {
    /// The part's title before its subtitle.
    pub title: String,
    /// Its sections (`part_id`s).
    pub part_ids: Vec<i64>,
    /// `text` (a text of 100 words or more: first seen to the first answer
    /// of its last question, away time left out) or `items` (separate
    /// questions: the median gap between first answers).
    pub kind: &'static str,
    /// Its seconds (per question for `items`); none with too few answers.
    pub seconds: Option<f64>,
    /// Words read a minute: the text and the questions for `text`, one
    /// question for `items`.
    pub wpm: Option<f64>,
    /// Peers with a time on the same part.
    pub peers: usize,
    /// Their median time.
    pub peers_median_s: Option<f64>,
    /// Its time over the peers' median: 0.5 is twice as fast.
    pub index: Option<f64>,
    /// Questions the key accepts.
    pub right: usize,
    /// Its read questions.
    pub of: usize,
    /// The peers' share of right answers on it.
    pub peers_right: Option<f64>,
}

/// The pace inversion.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Inversion {
    /// `yes`; `partly` (no long text above native speed); `no`; or
    /// `not_measurable` (it needs separate questions and mostly right long
    /// texts, with peers).
    pub verdict: &'static str,
    /// The median index of the separate questions' parts.
    pub items_index: Option<f64>,
    /// The median index of the long texts, mostly right.
    pub text_index: Option<f64>,
    /// The fastest long text, mostly right, in words a minute.
    pub fastest_text_wpm: Option<f64>,
    /// The fewest and the most peers of a part.
    pub peers_per_part: Option<(usize, usize)>,
}

/// One part's numbers before rounding (`Pace` of `review.py`).
struct Measured {
    /// The part.
    part: ReadPart,
    /// Whether it has a long text.
    long: bool,
    /// Its seconds.
    seconds: Option<f64>,
    /// The peers' seconds.
    peers: Vec<f64>,
    /// Words a minute.
    wpm: Option<f64>,
    /// Right and of.
    right: (usize, usize),
    /// The peers' share right.
    peers_right: Option<f64>,
}

impl Measured {
    /// Its time over the peers' median.
    fn index(&self) -> Option<f64> {
        let median = median(&self.peers)?;
        (median.abs() > f64::EPSILON).then_some(self.seconds? / median)
    }

    /// Whether most of its answers are right: speed then means reading.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a part has a few dozen questions"
    )]
    fn mostly_right(&self) -> bool {
        let (right, of) = self.right;
        of > 0 && right as f64 >= MOSTLY_RIGHT * of as f64
    }

    /// Its words a minute when it is a long text, mostly right.
    fn text_wpm(&self) -> Option<f64> {
        (self.long && self.mostly_right())
            .then_some(self.wpm)
            .flatten()
    }
}

/// The median of `values`; none when empty.
fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        length if length % 2 == 1 => sorted.get(middle).copied(),
        _ => Some((sorted.get(middle - 1)? + sorted.get(middle)?) / 2.0),
    }
}

/// The mean of `values`; none when empty.
#[expect(clippy::cast_precision_loss, reason = "a few dozen values")]
fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// The read parts of `attempt`: its sections grouped by the part's title
/// before any subtitle, in order (`read_parts` of `review.py`).
fn read_parts(data: &Data, attempt: i64) -> Vec<ReadPart> {
    let mut parts: Vec<ReadPart> = Vec::new();
    let items = data
        .attempts
        .get(&attempt)
        .map_or(&[][..], |found| &found.items);
    for item in items.iter().filter_map(|id| data.items.get(id)) {
        if !read_item(item) {
            continue;
        }
        let title = part_title(&item.title);
        let known = parts.iter().position(|(known, _)| known == title);
        let index = known.unwrap_or_else(|| {
            parts.push((title.to_owned(), Vec::new()));
            parts.len() - 1
        });
        if let Some((_, sections)) = parts.get_mut(index)
            && !sections.contains(&item.section_id)
        {
            sections.push(item.section_id);
        }
    }
    parts
}

/// The read questions of `sections` in `attempt` (`part_ids`).
fn part_ids(data: &Data, attempt: i64, sections: &[i64]) -> Vec<i64> {
    let items = data
        .attempts
        .get(&attempt)
        .map_or(&[][..], |found| &found.items);
    (items.iter().copied())
        .filter(|id| {
            (data.items.get(id))
                .is_some_and(|item| sections.contains(&item.section_id) && read_item(item))
        })
        .collect()
}

/// The content keys of `sections` in `attempt`.
fn keys(data: &Data, attempt: i64, sections: &[i64]) -> HashSet<String> {
    (part_ids(data, attempt, sections).iter())
        .filter_map(|id| data.items.get(id).map(|item| item.key.clone()))
        .collect()
}

/// The same part in the peers' attempts, other tests too: at least half
/// the questions of the smaller part share content (`same_parts`).
fn same_parts(data: &Data, sections: &[i64]) -> Vec<(i64, Vec<i64>)> {
    let mine = keys(data, data.attempt, sections);
    let mut matches = Vec::new();
    for (&peer, _) in data.peers() {
        for (_, theirs) in read_parts(data, peer) {
            let their_keys = keys(data, peer, &theirs);
            let shared = mine.intersection(&their_keys).count();
            #[expect(
                clippy::cast_precision_loss,
                reason = "a part has a few dozen questions"
            )]
            let enough = shared as f64 >= SAME_PART * mine.len().min(their_keys.len()) as f64;
            if !mine.is_empty() && !their_keys.is_empty() && enough {
                matches.push((peer, theirs));
            }
        }
    }
    matches
}

/// The seconds `sections` took in `attempt`, measured so two students
/// compare fairly (`part_seconds` of `review.py`); none with too few
/// answers or no first view.
fn part_seconds(data: &Data, attempt: i64, sections: &[i64], long: bool) -> Option<f64> {
    let ids: HashSet<i64> = part_ids(data, attempt, sections).into_iter().collect();
    let found = data.attempts.get(&attempt)?;
    let mut first: HashMap<i64, i64> = HashMap::new();
    for event in &found.events {
        if let (Kind::Answer, Some(item)) = (event.kind, event.item_id)
            && ids.contains(&item)
        {
            first.entry(item).or_insert(event.at);
        }
    }
    let mut times: Vec<i64> = first.into_values().collect();
    times.sort_unstable();
    let seen = sections
        .iter()
        .filter_map(|section| found.seen.get(section))
        .min();
    let events = &found.events;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a part has a few dozen questions"
    )]
    let most = times.len() as f64 >= MOST_ANSWERED * ids.len() as f64;
    if long && let (Some(&seen), Some(&last), true) = (seen, times.last(), most) {
        return Some(seconds(last - seen - away_between(events, seen, last)));
    }
    if !long && times.len() >= LEAST_ANSWERS {
        let gaps: Vec<f64> = (times.windows(2))
            .filter_map(|pair| pair.first().zip(pair.get(1)))
            .map(|(a, b)| seconds(b - a - away_between(events, *a, *b)))
            .collect();
        return median(&gaps);
    }
    None
}

/// Measures one part and the same part in the peers (`part_pace`).
fn measure(data: &Data, part: ReadPart) -> Measured {
    let sections = &part.1;
    let ids = part_ids(data, data.attempt, sections);
    let text_words: usize = (sections.iter())
        .map(|section| data.texts.get(section).map_or(0, |text| words(text)))
        .sum();
    let long = text_words >= LONG_TEXT;
    let seconds = part_seconds(data, data.attempt, sections, long);
    let (mut peers, mut shares) = (Vec::new(), Vec::new());
    for (peer, theirs) in same_parts(data, sections) {
        peers.extend(part_seconds(data, peer, &theirs, long));
        let known: Vec<bool> = (part_ids(data, peer, &theirs).iter())
            .filter_map(|id| data.right_by_key(peer, *id))
            .collect();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a part has a few dozen questions"
        )]
        let share = known.iter().filter(|right| **right).count() as f64 / known.len() as f64;
        if !known.is_empty() {
            shares.push(share);
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "word counts are small")]
    let counts: Vec<f64> = (ids.iter())
        .filter_map(|id| data.items.get(id).map(|item| item_words(item) as f64))
        .collect();
    #[expect(clippy::cast_precision_loss, reason = "word counts are small")]
    let read = if long {
        text_words as f64 + counts.iter().sum::<f64>()
    } else {
        mean(&counts).unwrap_or(0.0)
    };
    let wpm = seconds
        .filter(|seconds| seconds.abs() > f64::EPSILON)
        .map(|seconds| read / seconds * 60.0);
    let right = ids
        .iter()
        .filter(|id| data.right_by_key(data.attempt, **id) == Some(true))
        .count();
    Measured {
        long,
        seconds,
        peers,
        wpm,
        right: (right, ids.len()),
        peers_right: mean(&shares),
        part,
    }
}

/// Each read part's pace; with `part`, only the part that holds that
/// section is listed, while the inversion stays over every read part (it
/// compares the parts).
#[must_use]
pub fn report(data: &Data, part: Option<i64>) -> Pace {
    let measured: Vec<Measured> = (read_parts(data, data.attempt).into_iter())
        .map(|read| measure(data, read))
        .collect();
    let faster_than_native = (measured.iter())
        .filter_map(|one| {
            one.text_wpm()
                .filter(|wpm| *wpm > FAST_WPM)
                .map(|wpm| format!("{} {wpm:.0} wpm", one.part.0))
        })
        .collect();
    let inversion = inversion(&measured);
    let parts = (measured.into_iter())
        .filter(|one| part.is_none_or(|part| one.part.1.contains(&part)))
        .map(line)
        .collect();
    Pace {
        parts,
        faster_than_native,
        inversion,
    }
}

/// The pace inversion over `measured` (the end of `report_pace`).
fn inversion(measured: &[Measured]) -> Inversion {
    let short: Vec<f64> = measured
        .iter()
        .filter(|one| !one.long)
        .filter_map(Measured::index)
        .collect();
    let long: Vec<f64> = (measured.iter())
        .filter(|one| one.long && one.mostly_right())
        .filter_map(Measured::index)
        .collect();
    let with_peers = measured
        .iter()
        .filter(|one| !one.peers.is_empty())
        .map(|one| one.peers.len());
    let peers_per_part = with_peers
        .clone()
        .min()
        .zip(measured.iter().map(|one| one.peers.len()).max());
    let (Some(items_index), Some(text_index)) = (median(&short), median(&long)) else {
        return Inversion {
            verdict: "not_measurable",
            items_index: None,
            text_index: None,
            fastest_text_wpm: None,
            peers_per_part,
        };
    };
    let fastest = measured
        .iter()
        .filter_map(Measured::text_wpm)
        .fold(0.0, f64::max);
    let inverted = items_index >= SLOWER && text_index <= FASTER;
    let verdict = match (inverted, fastest > FAST_WPM) {
        (true, true) => "yes",
        (true, false) => "partly",
        (false, _) => "no",
    };
    Inversion {
        verdict,
        items_index: Some(round2(items_index)),
        text_index: Some(round2(text_index)),
        fastest_text_wpm: Some(fastest.round()),
        peers_per_part,
    }
}

/// `value` to two decimals, for an index.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// One part's line of the answer.
fn line(one: Measured) -> PacePart {
    let index = one.index().map(round2);
    PacePart {
        kind: if one.long { "text" } else { "items" },
        seconds: one.seconds.map(tenth),
        wpm: one.wpm.map(f64::round),
        peers: one.peers.len(),
        peers_median_s: median(&one.peers).map(tenth),
        index,
        right: one.right.0,
        of: one.right.1,
        peers_right: one.peers_right.map(round2),
        title: one.part.0,
        part_ids: one.part.1,
    }
}
