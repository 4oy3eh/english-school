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
        "SELECT student_id, id, section_id FROM exam_attempts WHERE assignment_id = $1",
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
           WHERE t.assignment_id = $1 AND a.answer <> ''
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
