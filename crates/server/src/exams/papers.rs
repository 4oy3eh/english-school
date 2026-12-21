//! Cambridge papers: which paper a section is sat in, and how many minutes
//! each paper takes. Ported from the previous version (`contracts/papers.py`
//! there).
//!
//! The paper of a section follows from the exam's level and the section's
//! skill, never from the section itself:
//!
//! | Level | Reading (+ Use of English) | Writing | Listening |
//! |---|---|---|---|
//! | Starters, Movers, Flyers, A2 Key | Reading & Writing | Reading & Writing | Listening |
//! | B1 Preliminary | Reading | Writing | Listening |
//! | B2 First, C1, C2 | Reading & Use of English | Writing | Listening |
//!
//! A reasoning test (`IQ`) is one paper whatever its sections' skills.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::content::{Level, Skill};

/// Longest a paper may take, in minutes.
pub const MAX_MINUTES: u16 = 600;

/// A paper of an exam, sat in one go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    /// Reading & Writing (Young Learners and A2 Key).
    ReadingWriting,
    /// Reading (B1 Preliminary).
    Reading,
    /// Reading & Use of English (B2 First, C1 Advanced, C2 Proficiency).
    ReadingUseOfEnglish,
    /// Writing (B1 and up).
    Writing,
    /// Listening.
    Listening,
    /// The whole reasoning test.
    Iq,
}

/// A paper with its minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PaperMinutes {
    /// The paper.
    pub paper: Paper,
    /// Minutes for it, from 1 to [`MAX_MINUTES`].
    pub minutes: u16,
}

/// The paper a section of `skill` is sat in at `level`.
#[must_use]
pub const fn paper_for(level: Level, skill: Skill) -> Paper {
    match (level, skill) {
        (Level::Iq, _) => Paper::Iq,
        (_, Skill::Listening) => Paper::Listening,
        (
            Level::PreA1Starters | Level::A1Movers | Level::A2Flyers | Level::A2Key,
            Skill::Reading | Skill::Writing,
        ) => Paper::ReadingWriting,
        (_, Skill::Writing) => Paper::Writing,
        (Level::B2First | Level::C1Advanced | Level::C2Proficiency, Skill::Reading) => {
            Paper::ReadingUseOfEnglish
        }
        (Level::B1Preliminary, Skill::Reading) => Paper::Reading,
    }
}

/// The papers of an exam at `level` with sections of `skills`, in the
/// order they first appear.
#[must_use]
pub fn papers_of(level: Level, skills: impl IntoIterator<Item = Skill>) -> Vec<Paper> {
    let mut papers = Vec::new();
    for skill in skills {
        let paper = paper_for(level, skill);
        if !papers.contains(&paper) {
            papers.push(paper);
        }
    }
    papers
}

/// The official minutes of `paper` at `level`, from the Cambridge
/// handbooks; Listening includes the time to transfer answers. Young
/// Learners' Listening has no fixed time, so the handbook's approximate one
/// is used. `None` for the reasoning test, which has no official time.
#[must_use]
pub const fn official_minutes(level: Level, paper: Paper) -> Option<u16> {
    // Listening, the reading paper (with Writing up to A2 Key, with Use of
    // English from B2), and Writing.
    let (listening, reading, writing) = match level {
        Level::Iq => return None,
        Level::PreA1Starters => (20, 20, 20),
        Level::A1Movers => (25, 30, 30),
        Level::A2Flyers => (25, 40, 40),
        Level::A2Key => (35, 60, 60),
        Level::B1Preliminary => (36, 45, 45),
        Level::B2First => (40, 75, 80),
        Level::C1Advanced | Level::C2Proficiency => (40, 90, 90),
    };
    match paper {
        Paper::Listening => Some(listening),
        Paper::ReadingWriting | Paper::Reading | Paper::ReadingUseOfEnglish => Some(reading),
        Paper::Writing => Some(writing),
        Paper::Iq => None,
    }
}

/// Minutes of a reasoning test until a teacher sets them: it has no
/// official time.
pub const IQ_MINUTES: u16 = 60;

/// The minutes of each of `papers` at `level`, in Cambridge order: the
/// `stored` ones, else the official ones, else [`IQ_MINUTES`]. A draft may
/// have a paper the exam has no minutes for yet.
#[must_use]
pub fn with_minutes(
    level: Level,
    papers: &[Paper],
    stored: &BTreeMap<Paper, u16>,
) -> Vec<PaperMinutes> {
    let mut papers = papers.to_vec();
    papers.sort_unstable();
    papers
        .into_iter()
        .map(|paper| PaperMinutes {
            paper,
            minutes: (stored.get(&paper).copied())
                .or_else(|| official_minutes(level, paper))
                .unwrap_or(IQ_MINUTES),
        })
        .collect()
}

/// Why the minutes of an exam cannot be set.
#[derive(Debug, PartialEq, Eq)]
pub enum MinutesError {
    /// A reasoning test needs its total time in the file.
    NoTotal,
    /// The minutes leave out a paper of the exam or name one it does not
    /// have.
    WrongPapers,
    /// A paper takes 0 minutes or more than [`MAX_MINUTES`].
    OutOfRange,
}

/// The minutes of each of `papers` at `level` when an exam is imported:
/// `given` per paper when the file has them, else `total` split by the
/// official times, else the official times.
///
/// # Errors
///
/// Refuses `given` minutes that do not cover exactly `papers` or are out of
/// range, and a reasoning test with neither.
pub fn initial_minutes(
    level: Level,
    papers: &[Paper],
    given: Option<&BTreeMap<Paper, u16>>,
    total: Option<u16>,
) -> Result<Vec<PaperMinutes>, MinutesError> {
    if let Some(given) = given {
        let minutes = papers
            .iter()
            .map(|paper| {
                given.get(paper).map(|&minutes| PaperMinutes {
                    paper: *paper,
                    minutes,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(MinutesError::WrongPapers)?;
        return check_minutes(papers, &minutes).map(|()| minutes);
    }
    // A paper without official minutes (IQ) weighs as much as any other.
    let weights: Vec<u16> = papers
        .iter()
        .map(|&paper| official_minutes(level, paper).unwrap_or(1))
        .collect();
    let minutes = match total {
        Some(total) => split_minutes(total, &weights),
        None if papers
            .iter()
            .all(|&paper| official_minutes(level, paper).is_some()) =>
        {
            weights
        }
        None => return Err(MinutesError::NoTotal),
    };
    let minutes: Vec<PaperMinutes> = papers
        .iter()
        .zip(minutes)
        .map(|(&paper, minutes)| PaperMinutes { paper, minutes })
        .collect();
    check_minutes(papers, &minutes).map(|()| minutes)
}

/// Checks that `minutes` name each of `papers` once, in any order, and
/// every one is from 1 to [`MAX_MINUTES`].
///
/// # Errors
///
/// [`MinutesError::WrongPapers`] or [`MinutesError::OutOfRange`].
pub fn check_minutes(papers: &[Paper], minutes: &[PaperMinutes]) -> Result<(), MinutesError> {
    let mut named: Vec<Paper> = minutes.iter().map(|each| each.paper).collect();
    named.sort_unstable();
    let mut wanted = papers.to_vec();
    wanted.sort_unstable();
    if named != wanted {
        return Err(MinutesError::WrongPapers);
    }
    if minutes
        .iter()
        .any(|each| each.minutes == 0 || each.minutes > MAX_MINUTES)
    {
        return Err(MinutesError::OutOfRange);
    }
    Ok(())
}

/// Splits `total` whole minutes in proportion to `weights` so the parts add
/// up to `total` exactly: each part is rounded down, and the minutes left
/// go to the largest remainders (the earlier part on a tie).
#[must_use]
pub fn split_minutes(total: u16, weights: &[u16]) -> Vec<u16> {
    let sum: u32 = weights.iter().map(|&weight| u32::from(weight)).sum();
    if sum == 0 {
        return split_minutes(total, &vec![1; weights.len()]);
    }
    let total = u32::from(total);
    let exact: Vec<u32> = weights
        .iter()
        .map(|&weight| total * u32::from(weight))
        .collect();
    let mut parts: Vec<u32> = exact.iter().map(|&scaled| scaled / sum).collect();
    let mut by_remainder: Vec<usize> = (0..parts.len()).collect();
    by_remainder.sort_by_key(|&index| std::cmp::Reverse(exact[index] % sum));
    let left = total - parts.iter().sum::<u32>();
    for &index in by_remainder.iter().take(usize::try_from(left).unwrap_or(0)) {
        parts[index] += 1;
    }
    parts
        .into_iter()
        .map(|part| u16::try_from(part).unwrap_or(u16::MAX))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_sits_in_its_levels_paper() {
        use Skill::{Listening, Reading, Writing};
        let papers = |level| papers_of(level, [Reading, Writing, Listening]);
        assert_eq!(
            papers(Level::A1Movers),
            [Paper::ReadingWriting, Paper::Listening]
        );
        assert_eq!(
            papers(Level::B1Preliminary),
            [Paper::Reading, Paper::Writing, Paper::Listening]
        );
        assert_eq!(
            papers(Level::C2Proficiency),
            [Paper::ReadingUseOfEnglish, Paper::Writing, Paper::Listening]
        );
        assert_eq!(papers(Level::Iq), [Paper::Iq]);
    }

    #[test]
    fn a_total_is_split_by_the_official_times_and_adds_up() {
        // A2 Key: 60 and 35 official; 90 in the file.
        let papers = [Paper::ReadingWriting, Paper::Listening];
        let minutes = initial_minutes(Level::A2Key, &papers, None, Some(90));
        let minutes: Vec<u16> = minutes
            .into_iter()
            .flatten()
            .map(|each| each.minutes)
            .collect();
        assert_eq!(minutes, [57, 33]);
        assert_eq!(split_minutes(10, &[1, 1, 1]), [4, 3, 3]);
        assert_eq!(split_minutes(5, &[0, 0]), [3, 2]);
    }

    #[test]
    fn without_a_total_the_official_times_are_taken() {
        let papers = [Paper::Reading, Paper::Writing, Paper::Listening];
        let minutes = initial_minutes(Level::B1Preliminary, &papers, None, None);
        let minutes: Vec<u16> = minutes
            .into_iter()
            .flatten()
            .map(|each| each.minutes)
            .collect();
        assert_eq!(minutes, [45, 45, 36]);
        assert_eq!(
            initial_minutes(Level::Iq, &[Paper::Iq], None, None),
            Err(MinutesError::NoTotal)
        );
    }

    #[test]
    fn given_minutes_must_cover_every_paper_in_range() {
        let papers = [Paper::ReadingWriting, Paper::Listening];
        let mut given = BTreeMap::from([(Paper::ReadingWriting, 50), (Paper::Listening, 30)]);
        let minutes = initial_minutes(Level::A2Key, &papers, Some(&given), Some(999));
        assert_eq!(
            minutes.map(|each| each.iter().map(|paper| paper.minutes).collect::<Vec<_>>()),
            Ok(vec![50, 30])
        );
        given.insert(Paper::Listening, 0);
        assert_eq!(
            initial_minutes(Level::A2Key, &papers, Some(&given), None),
            Err(MinutesError::OutOfRange)
        );
        given.remove(&Paper::Listening);
        assert_eq!(
            initial_minutes(Level::A2Key, &papers, Some(&given), None),
            Err(MinutesError::WrongPapers)
        );
    }

    #[test]
    fn a_paper_without_stored_minutes_takes_the_official_ones() {
        let stored = BTreeMap::from([(Paper::Listening, 30), (Paper::Writing, 99)]);
        let papers = [Paper::Listening, Paper::ReadingWriting];
        let minutes = |each: Vec<PaperMinutes>| {
            (each.into_iter())
                .map(|paper| (paper.paper, paper.minutes))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            minutes(with_minutes(Level::A2Key, &papers, &stored)),
            [(Paper::ReadingWriting, 60), (Paper::Listening, 30)]
        );
        assert_eq!(
            minutes(with_minutes(Level::Iq, &[Paper::Iq], &stored)),
            [(Paper::Iq, IQ_MINUTES)]
        );
    }
}
