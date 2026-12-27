//! The teacher's view of a mock exam: where each student of its on-site
//! test stands, read from the attempts (step 5.1b).

use std::{collections::HashMap, time::Duration};

use sqlx::PgConnection;

use super::messages::{AnsweredPart, StudentProgress};
use crate::{
    attempts::{
        ledger::{Attempts, times},
        time::{AttemptTime, Time},
    },
    db,
};

/// The progress of every student of test `assignment_id`, in the order of
/// `students`, and how long until the earliest deadline of a running
/// attempt, if any runs.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn progress(
    connection: &mut PgConnection,
    assignment_id: i64,
    students: &[i64],
) -> Result<(Vec<StudentProgress>, Option<Duration>), db::Error> {
    let attempts = sqlx::query!(
        "SELECT student_id, id, section_id FROM exam_attempts
         WHERE assignment_id = $1 AND replaced_at IS NULL",
        assignment_id
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut answered = answered_parts(connection, assignment_id).await?;
    let (times, now_ms) = times(connection, Attempts::OfTest(assignment_id)).await?;
    let mut next_ms: Option<i64> = None;
    let mut rows = Vec::with_capacity(students.len());
    for &user_id in students {
        let attempt = attempts.iter().find(|row| row.student_id == user_id);
        let time = attempt.and_then(|row| times.get(&row.id)).copied();
        if let Some(Time::Running { deadline_ms }) = time {
            next_ms = Some(next_ms.map_or(deadline_ms, |next| next.min(deadline_ms)));
        }
        rows.push(StudentProgress {
            user_id,
            time: time.map(|time| AttemptTime::new(time, now_ms)),
            section_id: attempt.and_then(|row| row.section_id),
            answered: answered.remove(&user_id).unwrap_or_default(),
        });
    }
    let until_next = next_ms.map(|next| {
        Duration::from_millis(u64::try_from(next.saturating_sub(now_ms)).unwrap_or_default())
    });
    Ok((rows, until_next))
}

/// The questions each student of the test answered, by student, per part.
async fn answered_parts(
    connection: &mut PgConnection,
    assignment_id: i64,
) -> Result<HashMap<i64, Vec<AnsweredPart>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT t.student_id, i.section_id, count(*) AS "count!"
           FROM attempt_answers a
           JOIN exam_attempts t ON t.id = a.attempt_id
           JOIN exam_items i ON i.id = a.item_id
           WHERE t.assignment_id = $1 AND t.replaced_at IS NULL AND a.answer <> ''
           GROUP BY t.student_id, i.section_id
           ORDER BY t.student_id, i.section_id"#,
        assignment_id
    )
    .fetch_all(connection)
    .await?;
    let mut by_student: HashMap<i64, Vec<AnsweredPart>> = HashMap::new();
    for row in rows {
        by_student
            .entry(row.student_id)
            .or_default()
            .push(AnsweredPart {
                section_id: row.section_id,
                count: u32::try_from(row.count).unwrap_or(u32::MAX),
            });
    }
    Ok(by_student)
}

/// Whether test `assignment_id` has attempts and every one is finished
/// (handed in, out of time or stopped, no minutes waiting): a mock exam is
/// checked together only then (step 5.1g).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn all_finished(
    connection: &mut PgConnection,
    assignment_id: i64,
) -> Result<bool, db::Error> {
    let (times, _) = times(connection, Attempts::OfTest(assignment_id)).await?;
    Ok(!times.is_empty()
        && times.values().all(|time| {
            matches!(
                time,
                Time::Stopped {
                    waiting_minutes: 0,
                    ..
                }
            )
        }))
}

/// The answers of test `assignment_id`'s attempts to `items`, as
/// `(student, item, answer)`: every student's, or only `student`'s.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn review_answers(
    connection: &mut PgConnection,
    assignment_id: i64,
    items: &[i64],
    student: Option<i64>,
) -> Result<Vec<(i64, i64, String)>, db::Error> {
    let rows = sqlx::query!(
        r#"SELECT t.student_id, a.item_id, a.answer
           FROM attempt_answers a
           JOIN exam_attempts t ON t.id = a.attempt_id
           WHERE t.assignment_id = $1 AND t.replaced_at IS NULL AND a.item_id = ANY($2)
             AND a.answer <> ''
             AND ($3::bigint IS NULL OR t.student_id = $3)
           ORDER BY a.item_id, t.student_id"#,
        assignment_id,
        items,
        student
    )
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.student_id, row.item_id, row.answer))
        .collect())
}
