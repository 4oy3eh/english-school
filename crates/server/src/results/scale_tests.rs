//! The approximate Cambridge English Scale score (`scale.rs`), checked
//! against the guide's tables (ENG/36303/V1/NOV23).

use super::{
    scale::{Cefr, Scale, ScaleOverall, ScaleStanding, SkillScale, estimate},
    table::SkillMarks,
};
use crate::exams::content::{
    Level,
    ReportedSkill::{self, Listening, Reading, UseOfEnglish, Writing},
};

/// Marked marks of `skill`: `awarded` of `max`.
const fn marks(skill: ReportedSkill, awarded: f64, max: f64) -> SkillMarks {
    SkillMarks {
        skill,
        awarded,
        max,
        waiting: 0,
    }
}

/// A score with its CEFR level.
const fn scored(score: u16, cefr: Option<Cefr>) -> ScaleStanding {
    ScaleStanding::Scored { score, cefr }
}

/// The standing of one skill at `level` with `awarded` of `max`.
fn one(level: Level, skill: ReportedSkill, awarded: f64, max: f64) -> Option<ScaleStanding> {
    let scale = estimate(level, &[marks(skill, awarded, max)])?;
    scale.skills.first().map(|each| each.standing)
}

/// One point of the guide: marks, score and CEFR level.
type Point = (f64, u16, Option<Cefr>);

/// Each of `points` of `skill` at `level`, full marks `full`, gives its score.
fn check_points(level: Level, skill: ReportedSkill, full: f64, points: [Point; 4]) {
    for (awarded, score, cefr) in points {
        assert_eq!(
            one(level, skill, awarded, full),
            Some(scored(score, cefr)),
            "{level:?} {skill:?} {awarded}"
        );
    }
}

#[test]
fn the_points_of_the_guide_give_their_scores() {
    let (a1, a2, b1) = (Some(Cefr::A1), Some(Cefr::A2), Some(Cefr::B1));
    let (b2, c1, c2) = (Some(Cefr::B2), Some(Cefr::C1), Some(Cefr::C2));
    let a2_key = [
        (28.0, 140, b1),
        (20.0, 120, a2),
        (13.0, 100, a1),
        (7.0, 82, None),
    ];
    check_points(Level::A2Key, Reading, 30.0, a2_key);
    let b1_listening = [
        (23.0, 160, b2),
        (18.0, 140, b1),
        (11.0, 120, a2),
        (5.0, 102, None),
    ];
    check_points(Level::B1Preliminary, Listening, 25.0, b1_listening);
    let b2_use = [
        (24.0, 180, c1),
        (18.0, 160, b2),
        (11.0, 140, b1),
        (7.0, 122, None),
    ];
    check_points(Level::B2First, UseOfEnglish, 28.0, b2_use);
    let c1_reading = [
        (43.0, 200, c2),
        (32.0, 180, c1),
        (23.0, 160, b2),
        (17.0, 142, None),
    ];
    check_points(Level::C1Advanced, Reading, 50.0, c1_reading);
    let c2_writing = [
        (34.0, 220, c2),
        (24.0, 200, c2),
        (16.0, 180, c1),
        (10.0, 162, None),
    ];
    check_points(Level::C2Proficiency, Writing, 40.0, c2_writing);
}

#[test]
fn between_two_points_the_score_runs_in_a_straight_line() {
    // B2 First Reading: 24 → 160, 37 → 180; 30 is 6/13 of the way: 169.2.
    assert_eq!(
        one(Level::B2First, Reading, 30.0, 42.0),
        Some(scored(169, Some(Cefr::B2)))
    );
    // C1 Advanced Listening: 18 → 180, 26 → 200; 22 is half way.
    assert_eq!(
        one(Level::C1Advanced, Listening, 22.0, 30.0),
        Some(scored(190, Some(Cefr::C1)))
    );
}

#[test]
fn full_marks_reach_the_highest_score_of_the_exam() {
    let highest = [
        (Level::A2Key, 30.0, 150, Cefr::B1),
        (Level::B1Preliminary, 32.0, 170, Cefr::B2),
        (Level::B2First, 42.0, 190, Cefr::C1),
        (Level::C1Advanced, 50.0, 210, Cefr::C2),
        (Level::C2Proficiency, 44.0, 230, Cefr::C2),
    ];
    for (level, full, score, cefr) in highest {
        assert_eq!(
            one(level, Reading, full, full),
            Some(scored(score, Some(cefr)))
        );
    }
    // A2 Key Reading: 28 → 140, 30 → 150; 29 is half way.
    assert_eq!(
        one(Level::A2Key, Reading, 29.0, 30.0),
        Some(scored(145, Some(Cefr::B1)))
    );
}

#[test]
fn below_the_lowest_point_nothing_is_reported() {
    assert_eq!(
        one(Level::B2First, Reading, 9.0, 42.0),
        Some(ScaleStanding::Below)
    );
    assert_eq!(
        one(Level::A2Key, Listening, 0.0, 25.0),
        Some(ScaleStanding::Below)
    );
    // Half a mark below the lowest point is below too.
    assert_eq!(
        one(Level::A2Key, Listening, 5.5, 25.0),
        Some(ScaleStanding::Below)
    );
}

#[test]
fn a_test_with_other_full_marks_is_compared_by_proportion() {
    // A2 Key Reading of 15 marks: 14 of 15 is 28 of 30.
    assert_eq!(
        one(Level::A2Key, Reading, 14.0, 15.0),
        Some(scored(140, Some(Cefr::B1)))
    );
    // B1 Preliminary Writing marked of 20: 12 of 20 is 24 of 40.
    assert_eq!(
        one(Level::B1Preliminary, Writing, 12.0, 20.0),
        Some(scored(140, Some(Cefr::B1)))
    );
}

#[test]
fn the_overall_score_is_the_rounded_mean_of_every_skill() {
    let skills = [
        marks(Reading, 28.0, 30.0),
        marks(Writing, 18.0, 30.0),
        marks(Listening, 17.0, 25.0),
    ];
    let scale = estimate(Level::A2Key, &skills);
    let expected = Scale {
        skills: vec![
            SkillScale {
                skill: Reading,
                standing: scored(140, Some(Cefr::B1)),
            },
            SkillScale {
                skill: Writing,
                standing: scored(120, Some(Cefr::A2)),
            },
            SkillScale {
                skill: Listening,
                standing: scored(120, Some(Cefr::A2)),
            },
        ],
        // (140 + 120 + 120) / 3 = 126.7.
        overall: ScaleOverall::Scored {
            score: 127,
            cefr: Some(Cefr::A2),
        },
        lowest: 82,
        highest: 150,
    };
    assert_eq!(scale, Some(expected));
}

#[test]
fn no_overall_score_without_every_skill_its_marks_and_a_reported_score() {
    let overall = |skills: &[SkillMarks]| estimate(Level::A2Key, skills).map(|scale| scale.overall);
    let reading = marks(Reading, 28.0, 30.0);
    let listening = marks(Listening, 17.0, 25.0);
    let writing = marks(Writing, 18.0, 30.0);
    assert_eq!(
        overall(&[reading.clone(), listening.clone()]),
        Some(ScaleOverall::NotEverySkill)
    );
    let waits = SkillMarks {
        waiting: 1,
        ..writing.clone()
    };
    assert_eq!(
        overall(&[reading.clone(), waits.clone(), listening]),
        Some(ScaleOverall::Waiting)
    );
    // Writing waits and listening is below: the marks may still change it.
    let weak = marks(Listening, 2.0, 25.0);
    assert_eq!(
        overall(&[reading.clone(), weak.clone(), waits]),
        Some(ScaleOverall::Waiting)
    );
    assert_eq!(
        overall(&[reading, writing, weak]),
        Some(ScaleOverall::Below)
    );
}

#[test]
fn a_skill_that_waits_for_marks_has_no_score_yet() {
    let waits = SkillMarks {
        waiting: 2,
        ..marks(Writing, 10.0, 30.0)
    };
    let scale = estimate(Level::A2Key, &[waits]);
    assert_eq!(
        scale.and_then(|scale| scale.skills.first().map(|each| each.standing)),
        Some(ScaleStanding::Waiting)
    );
}

#[test]
fn young_learners_and_the_reasoning_test_have_no_scale() {
    let skills = [marks(Reading, 10.0, 20.0)];
    for level in [
        Level::PreA1Starters,
        Level::A1Movers,
        Level::A2Flyers,
        Level::Iq,
    ] {
        assert_eq!(estimate(level, &skills), None, "{level:?}");
    }
}

#[test]
fn a_skill_outside_the_exams_tables_or_without_marks_is_left_out() {
    // A2 Key reports no Use of English; a skill of 0 marks has no share.
    let skills = [marks(UseOfEnglish, 5.0, 10.0), marks(Listening, 0.0, 0.0)];
    assert_eq!(estimate(Level::A2Key, &skills), None);
}
