//! Pieces several tools answer with: an attempt's time, a flag of the
//! integrity rules or of Claude Code's review and the marks of a skill,
//! each compact.

use schemars::JsonSchema;
use serde::Serialize;

use super::shared::{minutes_left, wire_name};
use crate::{
    attempts::time::AttemptTime,
    integrity::{
        reviews::{ClaudeFlag, Confidence, Sign},
        rules::{Flag, Severity},
    },
    results::table::SkillMarks,
};

/// Where a student's time at a test stands.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TimeView {
    /// `not_started`, `running`, `waiting` (the teacher gave minutes; they
    /// run once the student presses "Start") or `finished`.
    pub state: &'static str,
    /// While running: minutes left, rounded up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes_left: Option<i64>,
    /// While waiting: the minutes given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes_given: Option<u32>,
    /// Once finished: `submitted` or `time_up`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
}

impl TimeView {
    /// The view of `time`, `not_started` without one.
    #[must_use]
    pub fn of(time: Option<&AttemptTime>) -> Self {
        let mut view = Self {
            state: "not_started",
            minutes_left: None,
            minutes_given: None,
            ending: None,
        };
        match time {
            None => {}
            Some(AttemptTime::Running { remaining_ms, .. }) => {
                view.state = "running";
                view.minutes_left = Some(minutes_left(*remaining_ms));
            }
            Some(AttemptTime::Waiting { minutes }) => {
                view.state = "waiting";
                view.minutes_given = Some(*minutes);
            }
            Some(AttemptTime::Finished { ending }) => {
                view.state = "finished";
                view.ending = Some(wire_name(ending));
            }
        }
        view
    }
}

/// A flag the app's integrity rules raised on an attempt: a sign worth a
/// look, never a verdict and never part of the marks.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FlagView {
    /// `weak`, `medium` or `strong`.
    pub severity: String,
    /// The rule, such as `long_time_away`.
    pub rule: String,
}

impl FlagView {
    /// The views of `flags`, strongest first as the rules give them.
    #[must_use]
    pub fn all(flags: &[Flag]) -> Vec<Self> {
        flags
            .iter()
            .map(|flag| Self {
                severity: wire_name(&flag.severity),
                rule: serde_json::to_value(&flag.finding)
                    .ok()
                    .and_then(|finding| finding["rule"].as_str().map(str::to_owned))
                    .unwrap_or_default(),
            })
            .collect()
    }
}

/// A current flag of Claude Code's own integrity review (`flag_student`).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ClaudeFlagView {
    /// The flag, for `withdraw_flag`.
    pub flag_id: i64,
    /// The sign.
    pub sign: Sign,
    /// `low`, `medium` or `high`.
    pub confidence: Confidence,
    /// The part; none for the whole attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Raised while the attempt's time still ran.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub during_test: bool,
}

impl ClaudeFlagView {
    /// The views of `flags`, strongest first as they are read.
    #[must_use]
    pub fn all(flags: &[ClaudeFlag]) -> Vec<Self> {
        (flags.iter())
            .map(|flag| Self {
                flag_id: flag.id,
                sign: flag.sign,
                confidence: flag.confidence,
                part: flag.part.clone(),
                during_test: flag.during_test,
            })
            .collect()
    }
}

/// Whether `flags` hold one at least medium: worth the teacher's look.
#[must_use]
pub fn worth_a_look(flags: &[Flag]) -> bool {
    flags.iter().any(|flag| flag.severity >= Severity::Medium)
}

/// The marks of one skill that count.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillView {
    /// The skill, such as `reading` or `writing`.
    pub skill: String,
    /// Marks given.
    pub awarded: f64,
    /// Full marks.
    pub max: f64,
    /// Questions still waiting for a person's marks.
    #[serde(skip_serializing_if = "is_zero")]
    pub waiting: u32,
}

impl SkillView {
    /// The views of `skills`, in exam order.
    #[must_use]
    pub fn all(skills: &[SkillMarks]) -> Vec<Self> {
        skills
            .iter()
            .map(|skill| Self {
                skill: wire_name(&skill.skill),
                awarded: skill.awarded,
                max: skill.max,
                waiting: skill.waiting,
            })
            .collect()
    }
}

/// Marks given and full marks over every skill.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Total {
    /// Marks given.
    pub awarded: f64,
    /// Full marks.
    pub max: f64,
}

impl Total {
    /// The total of `skills`; `None` without any.
    #[must_use]
    pub fn of(skills: &[SkillMarks]) -> Option<Self> {
        (!skills.is_empty()).then(|| Self {
            awarded: skills.iter().map(|skill| skill.awarded).sum(),
            max: skills.iter().map(|skill| skill.max).sum(),
        })
    }
}

/// Whether `count` is zero, to leave it out of an answer.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
pub fn is_zero(count: &u32) -> bool {
    *count == 0
}
