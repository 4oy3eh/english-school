//! One student's work at a test for the teacher: the papers sat with their
//! keys, the answers, the marks, their sums by skill and the approximate
//! Cambridge English Scale score (`scale.rs`). The teacher's changes are
//! in `change.rs`.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG,
    feedback::{FeedbackWork, feedback_work},
    internal_error, job,
    scale::{self, Scale},
    table::SkillMarks,
    writing::{WritingWork, writing_work},
};
use crate::{
    AppState,
    attempts::{
        ledger::locked_time,
        time::{AttemptTime, Time},
    },
    auth::{AuthSession, Role},
    db,
    exams::{
        Section,
        content::{Level, ReportedSkill, Skill},
    },
    grading::Note,
    login,
};

/// The route of a student's work with its OpenAPI operation.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get_work))
}

/// The role of a task of a B1 "choose one" group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// It counts.
    Counts,
    /// Written but not counted; the teacher may choose it instead.
    Extra,
    /// Left blank while another counts.
    Unchosen,
}

/// The marks of one item of the work.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WorkMark {
    /// Item id.
    pub item_id: i64,
    /// Marks that count; `null` while the teacher has to mark it.
    pub awarded: Option<f64>,
    /// Marks the key gave; `null` for writing, colouring and drawing.
    pub by_key: Option<f64>,
    /// Marks of a fully right answer.
    pub max: f64,
    /// Why the key gave its marks, when not plain right or wrong.
    pub note: Option<Note>,
    /// Its role in a "choose one" group.
    pub choice: Option<Choice>,
    /// The teacher set `awarded`, or a subscale of the writing.
    pub by_teacher: bool,
}

/// An answer the student left.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WorkAnswer {
    /// Item id.
    pub item_id: i64,
    /// The answer as saved.
    pub answer: String,
}

/// A student's work at a test.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Work {
    /// The exam, for its pictures and recordings.
    pub exam_id: i64,
    /// Its level.
    pub level: Level,
    /// The attempt's time.
    pub time: AttemptTime,
    /// Marked at the time's last stop: the marks below hold and may be
    /// changed. Not while the student answers again.
    pub marked: bool,
    /// The sections of the papers sat, with their keys, as the version sat.
    pub sections: Vec<Section>,
    /// The answers left.
    pub answers: Vec<WorkAnswer>,
    /// The marks of every item; empty until marked.
    pub marks: Vec<WorkMark>,
    /// The written texts of the writing tasks marked by subscales: the
    /// AI's marks and reasons and the teacher's; empty until marked.
    pub writing: Vec<WritingWork>,
    /// The marks that count by skill, in exam order; empty until marked.
    pub skills: Vec<SkillMarks>,
    /// The feedback by skill written by the AI and approved by the
    /// teacher; `null` until marked.
    pub feedback: Option<FeedbackWork>,
    /// The approximate Cambridge English Scale score; `null` until marked
    /// and for an exam without a scale (Young Learners, the reasoning test).
    pub scale: Option<Scale>,
}

/// The work of student `student_id` at test `id`.
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/students/{student_id}/work",
    tag = TAG,
    params(
        ("id" = i64, Path, description = "Test id"),
        ("student_id" = i64, Path, description = "The student's id"),
    ),
    responses(
        (status = OK, description = "The work", body = Work),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "The student has not started the test"),
    ),
)]
async fn get_work(
    auth: AuthSession,
    State(state): State<AppState>,
    Path((id, student_id)): Path<(i64, i64)>,
) -> Result<Json<Work>, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let read = async {
        let mut connection = state.pool.acquire().await?;
        let Some(attempt) = attempt_of(&mut connection, id, student_id).await? else {
            return Ok(None);
        };
        drop(connection);
        // Graded now if its time just ran out and the sweep did not come yet.
        job::grade_one(&state.pool, attempt).await?;
        let mut connection = state.pool.acquire().await?;
        read_work(&mut connection, attempt).await
    };
    read.await
        .map_err(|error: db::Error| internal_error("read a work", &*error))?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// The attempt of `student` at test `id`, once started.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn attempt_of(
    connection: &mut PgConnection,
    id: i64,
    student: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM exam_attempts
         WHERE assignment_id = $1 AND student_id = $2 AND replaced_at IS NULL",
        id,
        student
    )
    .fetch_optional(connection)
    .await
}

/// The stop of attempt `id` that its marks are of, with when it was
/// graded in milliseconds since the epoch; `None` while it is not marked
/// at its time's last stop (the student answers, or the marks are coming).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn marked_stop(
    connection: &mut PgConnection,
    id: i64,
    time: Time,
) -> Result<Option<(i64, i64)>, sqlx::Error> {
    let Time::Stopped { at_ms, .. } = time else {
        return Ok(None);
    };
    let graded = sqlx::query!(
        r#"SELECT stopped_ms, (extract(epoch FROM graded_at) * 1000)::bigint AS "graded_ms!"
           FROM attempt_gradings WHERE attempt_id = $1"#,
        id
    )
    .fetch_optional(connection)
    .await?;
    Ok(graded
        .filter(|row| row.stopped_ms == at_ms)
        .map(|row| (at_ms, row.graded_ms)))
}

/// The work of attempt `id`; `None` when it no longer exists.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn read_work(connection: &mut PgConnection, id: i64) -> Result<Option<Work>, db::Error> {
    let Some((time, now_ms)) = locked_time(connection, id, false).await? else {
        return Ok(None);
    };
    let marked = marked_stop(connection, id, time).await?.is_some();
    let sat = job::sat_attempt(connection, id).await?;
    let texts: HashMap<i64, String> = (job::saved_answers(connection, id).await?.into_iter())
        .map(|(item_id, answer)| (item_id, answer.text))
        .collect();
    let (marks, writing, feedback) = if marked {
        let writing = writing_work(connection, id, &sat, &texts).await?;
        let feedback = feedback_work(connection, id, &sat).await?;
        (work_marks(connection, id).await?, writing, Some(feedback))
    } else {
        (Vec::new(), Vec::new(), None)
    };
    let mut answers: Vec<WorkAnswer> = (texts.into_iter())
        .map(|(item_id, answer)| WorkAnswer { item_id, answer })
        .collect();
    answers.sort_unstable_by_key(|answer| answer.item_id);
    let skills = skills_of(&sat.sections, &marks);
    Ok(Some(Work {
        exam_id: sat.exam_id,
        level: sat.level,
        time: AttemptTime::new(time, now_ms),
        marked,
        scale: scale::estimate(sat.level, &skills),
        skills,
        sections: sat.sections,
        answers,
        marks,
        writing,
        feedback,
    }))
}

/// The marks that count of `sections` by skill, in the order the skills
/// first come; empty without `marks`. A task of a "choose one" group that
/// does not count is left out, as in the results table.
#[must_use]
pub fn skills_of(sections: &[Section], marks: &[WorkMark]) -> Vec<SkillMarks> {
    let mut skills: Vec<SkillMarks> = Vec::new();
    for section in sections {
        let skill = reported_skill(section);
        let counted = (section.items.iter())
            .filter_map(|item| marks.iter().find(|mark| mark.item_id == item.id))
            .filter(|mark| matches!(mark.choice, None | Some(Choice::Counts)));
        for mark in counted {
            let index = (skills.iter().position(|each| each.skill == skill)).unwrap_or_else(|| {
                skills.push(SkillMarks {
                    skill,
                    awarded: 0.0,
                    max: 0.0,
                    waiting: 0,
                });
                skills.len() - 1
            });
            if let Some(sums) = skills.get_mut(index) {
                sums.awarded += mark.awarded.unwrap_or(0.0);
                sums.max += mark.max;
                sums.waiting += u32::from(mark.awarded.is_none());
            }
        }
    }
    skills
}

/// The skill the marks of `section` are reported under: its own, else its
/// paper's.
#[must_use]
pub fn reported_skill(section: &Section) -> ReportedSkill {
    section.reported_skill.unwrap_or(match section.skill {
        Skill::Reading => ReportedSkill::Reading,
        Skill::Listening => ReportedSkill::Listening,
        Skill::Writing => ReportedSkill::Writing,
    })
}

/// The marks of attempt `id`, by item id.
pub(super) async fn work_marks(
    connection: &mut PgConnection,
    id: i64,
) -> Result<Vec<WorkMark>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT m.item_id, m.awarded, m.by_key, m.max_marks, m.note, m.choice,
                  (o.item_id IS NOT NULL OR EXISTS (
                      SELECT 1 FROM criterion_overrides c
                      JOIN attempt_answers a ON a.attempt_id = c.attempt_id
                                            AND a.item_id = c.item_id
                                            AND a.revision = c.answer_revision
                      WHERE c.attempt_id = m.attempt_id AND c.item_id = m.item_id))
                      AS "by_teacher!"
           FROM attempt_marks m
           LEFT JOIN mark_overrides o ON o.attempt_id = m.attempt_id AND o.item_id = m.item_id
           WHERE m.attempt_id = $1
           ORDER BY m.item_id"#,
        id
    )
    .fetch_all(connection)
    .await?;
    let mut marks = Vec::with_capacity(rows.len());
    for row in rows {
        let choice = match row.choice.as_deref() {
            None => None,
            Some("counts") => Some(Choice::Counts),
            Some("extra") => Some(Choice::Extra),
            Some("unchosen") => Some(Choice::Unchosen),
            Some(other) => return Err(format!("unknown choice {other}").into()),
        };
        marks.push(WorkMark {
            item_id: row.item_id,
            awarded: row.awarded,
            by_key: row.by_key,
            max: row.max_marks,
            note: row.note.map(serde_json::from_value).transpose()?,
            choice,
            by_teacher: row.by_teacher,
        });
    }
    Ok(marks)
}
