//! The approximate Cambridge English Scale score of a work (step 3.3d), by
//! Cambridge's "A guide to converting practice test scores to Cambridge
//! English Scale scores" (ENG/36303/V1/NOV23,
//! <https://www.cambridgeenglish.org/images/210434-converting-practice-test-scores-to-cambridge-english-scale-scores.pdf>).
//!
//! For each exam and skill the guide gives the marks of an official
//! practice test at four points of the scale; between them the score runs
//! in a straight line, above the top one up to the paper's full marks at
//! the exam's highest score, and below the lowest one nothing is reported.
//! A test whose maximum differs from the official paper's is compared by
//! proportion. The guide warns the tables "should not be used to try to
//! predict precise scores in the live exam"; the page says "approximate".
//! Young Learners (Starters, Movers, Flyers) get shields, not a scale.

use serde::Serialize;
use utoipa::ToSchema;

use super::table::SkillMarks;
use crate::exams::content::{
    Level, ReportedSkill,
    ReportedSkill::{Listening, Reading, UseOfEnglish, Writing},
};

/// A level of the Common European Framework of Reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub enum Cefr {
    /// A1.
    A1,
    /// A2.
    A2,
    /// B1.
    B1,
    /// B2.
    B2,
    /// C1.
    C1,
    /// C2.
    C2,
}

/// Where one skill stands on the scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScaleStanding {
    /// A score the exam reports.
    Scored {
        /// The score on the Cambridge English Scale.
        score: u16,
        /// Its CEFR level; `null` below the lowest level the exam reports.
        cefr: Option<Cefr>,
    },
    /// Below the lowest score the exam reports.
    Below,
    /// A task of the skill waits for the teacher's marks.
    Waiting,
}

/// One skill's score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct SkillScale {
    /// The skill.
    pub skill: ReportedSkill,
    /// Where it stands.
    pub standing: ScaleStanding,
}

/// The overall score: the rounded mean of the skills' scores, as Cambridge
/// computes it but without Speaking, which is not run here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScaleOverall {
    /// Every skill of the exam has a score.
    Scored {
        /// The score on the Cambridge English Scale.
        score: u16,
        /// Its CEFR level; `null` below the lowest level the exam reports.
        cefr: Option<Cefr>,
    },
    /// The test did not include every skill of the exam.
    NotEverySkill,
    /// A skill waits for the teacher's marks.
    Waiting,
    /// A skill is below the lowest score the exam reports.
    Below,
}

/// The approximate scale scores of a work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Scale {
    /// The skills sat, in the order given.
    pub skills: Vec<SkillScale>,
    /// The overall score, or why there is none.
    pub overall: ScaleOverall,
    /// The lowest score the exam reports, such as 82 for A2 Key.
    pub lowest: u16,
    /// The highest score the exam reports, such as 150 for A2 Key.
    pub highest: u16,
}

/// One skill's table: the official paper's full marks and the marks at four
/// points of the scale, from the top down; the last is the lowest score the
/// exam reports, the one before it the lowest CEFR level it reports.
struct SkillTable {
    /// The skill.
    skill: ReportedSkill,
    /// Full marks of the official paper.
    full: u16,
    /// (marks, scale score), from the top down.
    anchors: [(u16, u16); 4],
}

/// One exam's tables.
struct ExamTable {
    /// The highest score the exam reports: full marks reach it.
    highest: u16,
    /// Its skills, in the guide's order.
    skills: &'static [SkillTable],
}

/// A skill's table.
const fn skill(skill: ReportedSkill, full: u16, anchors: [(u16, u16); 4]) -> SkillTable {
    SkillTable {
        skill,
        full,
        anchors,
    }
}

/// A2 Key and A2 Key for Schools (guide, page 3).
const A2_KEY: ExamTable = ExamTable {
    highest: 150,
    skills: &[
        skill(Reading, 30, [(28, 140), (20, 120), (13, 100), (7, 82)]),
        skill(Writing, 30, [(26, 140), (18, 120), (12, 100), (8, 82)]),
        skill(Listening, 25, [(23, 140), (17, 120), (11, 100), (6, 82)]),
    ],
};

/// B1 Preliminary and B1 Preliminary for Schools (guide, page 4).
const B1_PRELIMINARY: ExamTable = ExamTable {
    highest: 170,
    skills: &[
        skill(Reading, 32, [(29, 160), (23, 140), (13, 120), (5, 102)]),
        skill(Writing, 40, [(34, 160), (24, 140), (16, 120), (10, 102)]),
        skill(Listening, 25, [(23, 160), (18, 140), (11, 120), (5, 102)]),
    ],
};

/// B2 First and B2 First for Schools (guide, page 5).
const B2_FIRST: ExamTable = ExamTable {
    highest: 190,
    skills: &[
        skill(Reading, 42, [(37, 180), (24, 160), (16, 140), (10, 122)]),
        skill(
            UseOfEnglish,
            28,
            [(24, 180), (18, 160), (11, 140), (7, 122)],
        ),
        skill(Writing, 40, [(34, 180), (24, 160), (16, 140), (10, 122)]),
        skill(Listening, 30, [(27, 180), (18, 160), (12, 140), (8, 122)]),
    ],
};

/// C1 Advanced (guide, page 6).
const C1_ADVANCED: ExamTable = ExamTable {
    highest: 210,
    skills: &[
        skill(Reading, 50, [(43, 200), (32, 180), (23, 160), (17, 142)]),
        skill(
            UseOfEnglish,
            28,
            [(23, 200), (16, 180), (11, 160), (8, 142)],
        ),
        skill(Writing, 40, [(34, 200), (24, 180), (16, 160), (10, 142)]),
        skill(Listening, 30, [(26, 200), (18, 180), (13, 160), (11, 142)]),
    ],
};

/// C2 Proficiency (guide, page 7).
const C2_PROFICIENCY: ExamTable = ExamTable {
    highest: 230,
    skills: &[
        skill(Reading, 44, [(36, 220), (28, 200), (22, 180), (14, 162)]),
        skill(
            UseOfEnglish,
            28,
            [(22, 220), (17, 200), (13, 180), (9, 162)],
        ),
        skill(Writing, 40, [(34, 220), (24, 200), (16, 180), (10, 162)]),
        skill(Listening, 30, [(24, 220), (18, 200), (14, 180), (10, 162)]),
    ],
};

/// The tables of `level`; `None` for an exam without a scale.
const fn table_of(level: Level) -> Option<&'static ExamTable> {
    match level {
        Level::A2Key => Some(&A2_KEY),
        Level::B1Preliminary => Some(&B1_PRELIMINARY),
        Level::B2First => Some(&B2_FIRST),
        Level::C1Advanced => Some(&C1_ADVANCED),
        Level::C2Proficiency => Some(&C2_PROFICIENCY),
        Level::PreA1Starters | Level::A1Movers | Level::A2Flyers | Level::Iq => None,
    }
}

/// The approximate scale scores of the marks `skills` of an exam at
/// `level`; `None` for an exam without a scale or when no skill sat has
/// one. A skill the exam's tables do not have is left out.
#[must_use]
pub fn estimate(level: Level, skills: &[SkillMarks]) -> Option<Scale> {
    let table = table_of(level)?;
    let rows: Vec<(SkillScale, &SkillTable)> = (skills.iter())
        .filter(|marks| marks.max > 0.0)
        .filter_map(|marks| {
            let row = table.skills.iter().find(|row| row.skill == marks.skill)?;
            let standing = if marks.waiting > 0 {
                ScaleStanding::Waiting
            } else {
                standing_of(table, row, marks.awarded / marks.max)
            };
            Some((
                SkillScale {
                    skill: marks.skill,
                    standing,
                },
                row,
            ))
        })
        .collect();
    let first = rows.first()?.1;
    let every_skill =
        (table.skills.iter()).all(|row| rows.iter().any(|(scale, _)| scale.skill == row.skill));
    let skills: Vec<SkillScale> = rows.into_iter().map(|(scale, _)| scale).collect();
    Some(Scale {
        overall: if every_skill {
            overall_of(first, &skills)
        } else {
            ScaleOverall::NotEverySkill
        },
        skills,
        lowest: first.anchors[3].1,
        highest: table.highest,
    })
}

/// Where a skill whose share of its full marks is `share` stands.
fn standing_of(table: &ExamTable, row: &SkillTable, share: f64) -> ScaleStanding {
    let marks = share.clamp(0.0, 1.0) * f64::from(row.full);
    let top = (f64::from(row.full), f64::from(table.highest));
    let points = std::iter::once(top)
        .chain((row.anchors.iter()).map(|&(marks, score)| (f64::from(marks), f64::from(score))));
    let mut higher = top;
    for (low_marks, low_score) in points {
        if marks >= low_marks {
            let (high_marks, high_score) = higher;
            let score = if high_marks > low_marks {
                low_score
                    + (marks - low_marks) / (high_marks - low_marks) * (high_score - low_score)
            } else {
                high_score
            };
            let score = whole(score);
            return ScaleStanding::Scored {
                score,
                cefr: cefr_of(row, score),
            };
        }
        higher = (low_marks, low_score);
    }
    ScaleStanding::Below
}

/// The overall score of `skills`, every skill of the exam present; `row`
/// gives the exam's lowest CEFR level. A skill that waits comes before one
/// below the lowest score: the teacher's marks may still change it.
fn overall_of(row: &SkillTable, skills: &[SkillScale]) -> ScaleOverall {
    let standings = || skills.iter().map(|scale| scale.standing);
    if standings().any(|standing| standing == ScaleStanding::Waiting) {
        return ScaleOverall::Waiting;
    }
    let scores: Vec<u16> = standings()
        .filter_map(|standing| match standing {
            ScaleStanding::Scored { score, .. } => Some(score),
            ScaleStanding::Below | ScaleStanding::Waiting => None,
        })
        .collect();
    if scores.len() < skills.len() || scores.is_empty() {
        return ScaleOverall::Below;
    }
    let sum: u32 = scores.iter().copied().map(u32::from).sum();
    let count = u32::try_from(scores.len()).unwrap_or(u32::MAX);
    let score = whole(f64::from(sum) / f64::from(count));
    ScaleOverall::Scored {
        score,
        cefr: cefr_of(row, score),
    }
}

/// The CEFR level of `score`; `None` below the lowest level the exam
/// reports (the third point of `row`, such as 100 for A2 Key).
fn cefr_of(row: &SkillTable, score: u16) -> Option<Cefr> {
    if score < row.anchors[2].1 {
        return None;
    }
    [
        (200, Cefr::C2),
        (180, Cefr::C1),
        (160, Cefr::B2),
        (140, Cefr::B1),
        (120, Cefr::A2),
        (100, Cefr::A1),
    ]
    .into_iter()
    .find_map(|(lowest, cefr)| (score >= lowest).then_some(cefr))
}

/// `score` rounded to a whole number, halves away from zero.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a score lies between the exam's lowest and highest scores, 82 to 230"
)]
fn whole(score: f64) -> u16 {
    score.round().clamp(0.0, f64::from(u16::MAX)) as u16
}
