//! Reading and writing an attempt's time ledger: the plan stored at the
//! start, the events after it, and the database's clock, turned into a
//! [`Time`] by [`time_at`].

use std::collections::HashMap;

use sqlx::PgConnection;

use super::time::{Event, Plan, Time, time_at};

/// Which attempts to read.
#[derive(Debug, Clone, Copy)]
pub enum Attempts {
    /// Every attempt.
    All,
    /// The attempts of this student.
    OfStudent(i64),
    /// This attempt.
    One(i64),
    /// The current attempts at this test: none a reset replaced.
    OfTest(i64),
}

/// The time of each attempt chosen, by attempt id, and the database's
/// clock it was read at, in milliseconds since the epoch.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn times(
    connection: &mut PgConnection,
    which: Attempts,
) -> Result<(HashMap<i64, Time>, i64), sqlx::Error> {
    let (attempt, student, test) = match which {
        Attempts::All => (None, None, None),
        Attempts::OfStudent(student) => (None, Some(student), None),
        Attempts::One(attempt) => (Some(attempt), None, None),
        Attempts::OfTest(test) => (None, None, Some(test)),
    };
    let now_ms = sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint AS "now!""#
    )
    .fetch_one(&mut *connection)
    .await?;
    let plans = sqlx::query!(
        r#"SELECT t.id, t.minutes, s.extra_minutes,
                  (extract(epoch FROM t.started_at) * 1000)::bigint AS "started_ms!",
                  (extract(epoch FROM a.closes_at) * 1000)::bigint AS closes_ms
           FROM exam_attempts t
           JOIN assignments a ON a.id = t.assignment_id
           JOIN assignment_students s
               ON s.assignment_id = t.assignment_id AND s.student_id = t.student_id
           WHERE ($1::bigint IS NULL OR t.id = $1) AND ($2::bigint IS NULL OR t.student_id = $2)
               AND ($3::bigint IS NULL OR (t.assignment_id = $3 AND t.replaced_at IS NULL))"#,
        attempt,
        student,
        test
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut events = events(connection, attempt, student, test).await?;
    let times = plans
        .into_iter()
        .map(|row| {
            let plan = Plan {
                started_ms: row.started_ms,
                test_minutes: u16::try_from(row.minutes).unwrap_or_default(),
                extra_minutes: u16::try_from(row.extra_minutes).unwrap_or_default(),
                // An on-site test has no close time.
                closes_ms: row.closes_ms.unwrap_or(i64::MAX),
            };
            let events = events.remove(&row.id).unwrap_or_default();
            (row.id, time_at(&plan, &events, now_ms))
        })
        .collect();
    Ok((times, now_ms))
}

/// The events of the attempts chosen as in [`times`], in order, by
/// attempt id. A row that does not read as an event is skipped: the
/// table's checks rule it out.
async fn events(
    connection: &mut PgConnection,
    attempt: Option<i64>,
    student: Option<i64>,
    test: Option<i64>,
) -> Result<HashMap<i64, Vec<Event>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT e.attempt_id, e.kind, e.minutes,
                  (extract(epoch FROM e.at) * 1000)::bigint AS "at_ms!"
           FROM attempt_time_events e
           JOIN exam_attempts t ON t.id = e.attempt_id
           WHERE ($1::bigint IS NULL OR t.id = $1) AND ($2::bigint IS NULL OR t.student_id = $2)
               AND ($3::bigint IS NULL OR (t.assignment_id = $3 AND t.replaced_at IS NULL))
           ORDER BY e.attempt_id, e.id"#,
        attempt,
        student,
        test
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, Vec<Event>> = HashMap::new();
    for row in rows {
        let at_ms = row.at_ms;
        let event = match (row.kind.as_str(), row.minutes) {
            ("grant", Some(minutes)) => Event::Grant {
                at_ms,
                minutes: u16::try_from(minutes).unwrap_or_default(),
            },
            ("resume", _) => Event::Resume { at_ms },
            ("submit", _) => Event::Submit { at_ms },
            (kind, _) => {
                tracing::error!(
                    attempt = row.attempt_id,
                    kind,
                    "attempts: unknown time event"
                );
                continue;
            }
        };
        by_attempt.entry(row.attempt_id).or_default().push(event);
    }
    Ok(by_attempt)
}

/// The time of attempt `id` with its row locked until the transaction
/// ends: `exclusive` for a change of its time (a grant, a resume, a
/// submit), shared for a save, so saves do not wait for each other but a
/// submit waits for them. `None` when there is no such attempt.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn locked_time(
    connection: &mut PgConnection,
    id: i64,
    exclusive: bool,
) -> Result<Option<(Time, i64)>, sqlx::Error> {
    let found = if exclusive {
        sqlx::query_scalar!("SELECT id FROM exam_attempts WHERE id = $1 FOR UPDATE", id)
            .fetch_optional(&mut *connection)
            .await?
    } else {
        sqlx::query_scalar!("SELECT id FROM exam_attempts WHERE id = $1 FOR SHARE", id)
            .fetch_optional(&mut *connection)
            .await?
    };
    if found.is_none() {
        return Ok(None);
    }
    let (mut times, now_ms) = times(connection, Attempts::One(id)).await?;
    Ok(times.remove(&id).map(|time| (time, now_ms)))
}

/// A change of an attempt's time, as stored.
#[derive(Debug, Clone, Copy)]
pub enum Change {
    /// The teacher with this id gave minutes.
    Grant {
        /// The teacher.
        by: i64,
        /// The minutes.
        minutes: u16,
    },
    /// The student pressed "Start" again.
    Resume,
    /// The student submitted.
    Submit,
}

/// Writes `change` to attempt `id`'s ledger at the database's clock; the
/// caller holds the attempt's row ([`locked_time`] with `exclusive`).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn record(
    connection: &mut PgConnection,
    id: i64,
    change: Change,
) -> Result<(), sqlx::Error> {
    let (kind, minutes, by) = match change {
        Change::Grant { by, minutes } => ("grant", i16::try_from(minutes).ok(), Some(by)),
        Change::Resume => ("resume", None, None),
        Change::Submit => ("submit", None, None),
    };
    sqlx::query!(
        "INSERT INTO attempt_time_events (attempt_id, kind, minutes, granted_by, at)
         VALUES ($1, $2, $3, $4, clock_timestamp())",
        id,
        kind,
        minutes,
        by
    )
    .execute(connection)
    .await?;
    Ok(())
}
