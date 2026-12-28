//! Parts against each other and against the peers: the pace inversion and
//! hard parts better than easy ones (`hard_over_easy`), a strong part next
//! to a weak one (`strong_and_weak`), a long text read faster than a
//! native reader (`faster_than_native`), many moves between parts
//! (`many_moves`). From the timeline's `pace` where it has the numbers.

use super::{
    super::{
        Data,
        pace::{self, PacePart},
        text::words,
    },
    Flag, MIN_PEERS, Tier, count, median, mostly_right,
};
use crate::integrity::events::Kind;

/// Words a minute of an adult native reader of non-fiction (Brysbaert
/// 2019, 190 studies): a long text read faster than this, nearly all
/// right, was not read by the student.
const NATIVE_WPM: f64 = 238.0;

/// A text a native reads in a minute or more is a long one: faster than a
/// native on it is an annul, on a shorter one a suspicion.
const LONG_TEXT_NATIVE_S: f64 = 60.0;

/// Peers' share right by which the easiest part must beat the hardest
/// for "hard" and "easy" to mean something.
const HARD_GAP: f64 = 0.2;

/// Share right by which the student does better on the hard part than on
/// the easy one.
const INVERTED_BY: f64 = 0.3;

/// A strong part: this share right or more …
const STRONG: f64 = 0.8;

/// … a weak part: this share right or less …
const WEAK: f64 = 0.4;

/// … each this far from the peers' share on the same part.
const FROM_PEERS: f64 = 0.2;

/// Fewest marked questions of a part compared.
const PART_MIN_QUESTIONS: usize = 3;

/// Moves between parts, per part of the exam, against the peers' median:
/// this many times as many …
const MOVES_FACTOR: f64 = 2.0;

/// … and at least this many moves more than the peers' median.
const MOVES_MARGIN: f64 = 6.0;

/// Every check on the attempt `data.attempt`.
pub(super) fn check(data: &Data, flags: &mut Vec<Flag>) {
    let found = pace::report(data, None);
    inversion(&found, flags);
    hard_over_easy(&found.parts, flags);
    faster_than_native(data, &found.parts, flags);
    strong_and_weak(data, flags);
    moves(data, flags);
}

/// The pace inversion of `pace` (`yes` or `partly`): suspicion.
fn inversion(found: &pace::Pace, flags: &mut Vec<Flag>) {
    let inversion = &found.inversion;
    if !matches!(inversion.verdict, "yes" | "partly") {
        return;
    }
    let (items, text) = (
        inversion.items_index.unwrap_or(0.0),
        inversion.text_index.unwrap_or(0.0),
    );
    let fastest = inversion.fastest_text_wpm.unwrap_or(0.0);
    let evidence = format!(
        "Pace inversion ({}): ×{items} the peers' time on the separate questions, ×{text} on \
         the long texts, the fastest long text {fastest:.0} words a minute.",
        inversion.verdict
    );
    let numbers = [
        ("items_index", items),
        ("text_index", text),
        ("fastest_text_wpm", fastest),
    ];
    flags.push(Flag::new(
        "pace_inversion",
        Tier::Suspicion,
        None,
        &numbers,
        evidence,
    ));
}

/// A read part's share right.
fn share(part: &PacePart) -> f64 {
    if part.of == 0 {
        return 0.0;
    }
    count(part.right) / count(part.of)
}

/// Better on the part the peers found hardest than on the one they found
/// easiest: suspicion.
fn hard_over_easy(parts: &[PacePart], flags: &mut Vec<Flag>) {
    let known: Vec<(&PacePart, f64)> = (parts.iter())
        .filter(|part| part.of >= PART_MIN_QUESTIONS)
        .filter_map(|part| part.peers_right.map(|peers| (part, peers)))
        .collect();
    let hardest = known.iter().min_by(|a, b| a.1.total_cmp(&b.1));
    let easiest = known.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    let (Some((hard, hard_peers)), Some((easy, easy_peers))) = (hardest, easiest) else {
        return;
    };
    if easy_peers - hard_peers < HARD_GAP || share(hard) - share(easy) < INVERTED_BY {
        return;
    }
    let evidence = format!(
        "{} of {} right on {} (peers {:.0} %) against {} of {} on {} (peers {:.0} %): better \
         on the hardest part than on the easiest.",
        hard.right,
        hard.of,
        hard.title,
        hard_peers * 100.0,
        easy.right,
        easy.of,
        easy.title,
        easy_peers * 100.0
    );
    let numbers = [
        ("hard_share", share(hard)),
        ("hard_peers", *hard_peers),
        ("easy_share", share(easy)),
        ("easy_peers", *easy_peers),
    ];
    let part = hard.part_ids.first().copied();
    flags.push(Flag::new(
        "hard_over_easy",
        Tier::Suspicion,
        part,
        &numbers,
        evidence,
    ));
}

/// A long text read faster than a native, nearly all right: annul when a
/// native needs a minute or more for it, else suspicion.
fn faster_than_native(data: &Data, parts: &[PacePart], flags: &mut Vec<Flag>) {
    for part in parts.iter().filter(|part| part.kind == "text") {
        let Some(wpm) = part.wpm.filter(|wpm| *wpm > NATIVE_WPM) else {
            continue;
        };
        if !mostly_right(part.right, part.of) {
            continue;
        }
        let text_words: usize = (part.part_ids.iter())
            .map(|section| data.texts.get(section).map_or(0, |text| words(text)))
            .sum();
        let native_s = count(text_words) / NATIVE_WPM * 60.0;
        let tier = if native_s >= LONG_TEXT_NATIVE_S {
            Tier::Annul
        } else {
            Tier::Suspicion
        };
        let peers =
            (part.peers_median_s).map_or_else(|| "unknown".to_owned(), |s| format!("{s} s"));
        let evidence = format!(
            "{} ({text_words} words) read at {wpm:.0} words a minute, {} of {} right; a native \
             reads 238 (Brysbaert 2019); the peers' median {peers}.",
            part.title, part.right, part.of,
        );
        let numbers = [
            ("wpm", wpm),
            ("words", count(text_words)),
            ("seconds", part.seconds.unwrap_or(0.0)),
            ("native_s", native_s),
            ("right", count(part.right)),
            ("of", count(part.of)),
        ];
        let section = part.part_ids.first().copied();
        flags.push(Flag::new(
            "faster_than_native",
            tier,
            section,
            &numbers,
            evidence,
        ));
    }
}

/// A part's shares right: the student's and the peers' on the same
/// questions.
struct PartShare {
    /// The part.
    section: i64,
    /// The student's share right.
    mine: f64,
    /// The peers' share right.
    peers: f64,
}

/// The parts of the attempt in order (not Writing).
fn sections(data: &Data) -> Vec<i64> {
    let mut sections: Vec<i64> = Vec::new();
    for item in &data.own().items {
        let found = data
            .items
            .get(item)
            .filter(|found| found.skill != "writing");
        if let Some(section) = found.map(|found| found.section_id)
            && !sections.contains(&section)
        {
            sections.push(section);
        }
    }
    sections
}

/// Each part of the attempt with [`PART_MIN_QUESTIONS`] marked questions
/// the peers answered too.
fn part_shares(data: &Data) -> Vec<PartShare> {
    let mut shares = Vec::new();
    for section in sections(data) {
        let (mut right, mut of, mut peers_right, mut peers_of) = (0, 0, 0, 0);
        let items = (data.own().items.iter())
            .filter(|item| (data.items.get(item)).is_some_and(|found| found.section_id == section));
        for item in items {
            let (Some(mine), Some(peers)) = (
                data.right_by_key(data.attempt, *item),
                data.peer_share(*item),
            ) else {
                continue;
            };
            of += 1;
            right += usize::from(mine);
            peers_right += peers.right;
            peers_of += peers.of;
        }
        if of >= PART_MIN_QUESTIONS && peers_of > 0 {
            shares.push(PartShare {
                section,
                mine: count(right) / count(of),
                peers: f64::from(peers_right) / f64::from(peers_of),
            });
        }
    }
    shares
}

/// A part far above the peers next to one far below: suspicion, the
/// strong part to inspect.
fn strong_and_weak(data: &Data, flags: &mut Vec<Flag>) {
    let shares = part_shares(data);
    let strong = (shares.iter())
        .filter(|part| part.mine >= STRONG && part.mine - part.peers >= FROM_PEERS)
        .max_by(|a, b| (a.mine - a.peers).total_cmp(&(b.mine - b.peers)));
    let weak = (shares.iter())
        .filter(|part| part.mine <= WEAK && part.peers - part.mine >= FROM_PEERS)
        .max_by(|a, b| (a.peers - a.mine).total_cmp(&(b.peers - b.mine)));
    let (Some(strong), Some(weak)) = (strong, weak) else {
        return;
    };
    let evidence = format!(
        "{} {:.0} % right (peers {:.0} %) next to {} {:.0} % (peers {:.0} %): inspect the \
         strong part.",
        data.part_name(strong.section),
        strong.mine * 100.0,
        strong.peers * 100.0,
        data.part_name(weak.section),
        weak.mine * 100.0,
        weak.peers * 100.0
    );
    let numbers = [
        ("strong_share", strong.mine),
        ("strong_peers", strong.peers),
        ("weak_share", weak.mine),
        ("weak_peers", weak.peers),
    ];
    flags.push(Flag::new(
        "strong_and_weak",
        Tier::Suspicion,
        Some(strong.section),
        &numbers,
        evidence,
    ));
}

/// Moves between parts of `attempt` and the moves per part of its exam;
/// none without moves.
fn moves_per_part(data: &Data, attempt: i64) -> Option<(usize, f64)> {
    let found = data.attempts.get(&attempt)?;
    let mut last: Option<Option<i64>> = None;
    let mut moves = 0;
    for event in found.events.iter().filter(|event| event.kind == Kind::Part) {
        if last.is_some_and(|last| last != event.section_id) {
            moves += 1;
        }
        last = Some(event.section_id);
    }
    last?;
    let mut parts: Vec<i64> = (found.items.iter())
        .filter_map(|item| data.items.get(item).map(|found| found.section_id))
        .collect();
    parts.dedup();
    Some((moves, count(moves) / count(parts.len().max(1))))
}

/// Many more moves between parts than the peers, per part of the exam:
/// suspicion.
fn moves(data: &Data, flags: &mut Vec<Flag>) {
    let Some((moves, per_part)) = moves_per_part(data, data.attempt) else {
        return;
    };
    let peers: Vec<(usize, f64)> = (data.peers())
        .filter_map(|(id, _)| moves_per_part(data, *id))
        .collect();
    let ratios: Vec<f64> = peers.iter().map(|(_, ratio)| *ratio).collect();
    let counts: Vec<f64> = peers.iter().map(|(moves, _)| count(*moves)).collect();
    let (Some(peer_ratio), Some(peer_moves)) = (median(&ratios), median(&counts)) else {
        return;
    };
    let many = per_part >= MOVES_FACTOR * peer_ratio && count(moves) - peer_moves >= MOVES_MARGIN;
    if peers.len() < MIN_PEERS || !many {
        return;
    }
    let evidence = format!(
        "{moves} moves between parts ({per_part:.1} per part) against the peers' median \
         {peer_moves:.0} ({peer_ratio:.1} per part, {} peers): look at what changed on each \
         return to a part.",
        peers.len()
    );
    let numbers = [
        ("moves", count(moves)),
        ("per_part", per_part),
        ("peers_median", peer_moves),
        ("peers_per_part", peer_ratio),
        ("peers", count(peers.len())),
    ];
    flags.push(Flag::new(
        "many_moves",
        Tier::Suspicion,
        None,
        &numbers,
        evidence,
    ));
}
