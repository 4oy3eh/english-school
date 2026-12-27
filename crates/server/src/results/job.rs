//! Grading as a job: an attempt is graded once per stop of its time, in
//! the transaction that holds its row, so a run twice grades once. A
//! submit grades before the student gets the answer; an attempt whose time
//! ran out is graded by the sweep, at the server's start and every minute,
//! once the saves still on the way are taken (`SAVE_GRACE_MS`).

use std::{collections::HashMap, time::Duration};

use sqlx::{PgConnection, PgPool};

use super::{
    feedback,
    marks::{
        Answer, AnswerEvent, ItemMark, LastEvent, Moments, SatItem, Teacher, answer_events,
        mark_items,
    },
    writing,
};
use crate::{
    attempts::{
        ledger::{Attempts, locked_time, times},
        time::Time,
    },
    db,
    exams::{
        Section,
        content::{Level, from_text},
        exam::load_sections,
        papers::Paper,
    },
    grading::Role,
};

/// How often the sweep looks for attempts whose time ran out.
pub const SWEEP_EVERY: Duration = Duration::from_mins(1);

/// The stop of `time` that is due for grading at `now_ms`: a submit at
/// once, a time-up once no save is taken any more.
fn due_stop(time: Time, now_ms: i64) -> Option<i64> {
    match time {
        Time::Stopped { at_ms, .. } if !time.takes_answers(now_ms) => Some(at_ms),
        Time::Stopped { .. } | Time::Running { .. } => None,
    }
}

/// Grades attempt `id` when its time stopped for good and that stop was
/// not graded yet; `time` and `now_ms` are what [`locked_time`] read with
/// the row locked exclusively, which the caller holds until it commits.
/// Whether it graded.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn grade_if_due(
    connection: &mut PgConnection,
    id: i64,
    time: Time,
    now_ms: i64,
) -> Result<bool, db::Error> {
    let Some(stopped_ms) = due_stop(time, now_ms) else {
        return Ok(false);
    };
    let before = sqlx::query!(
        r#"SELECT stopped_ms, (extract(epoch FROM graded_at) * 1000)::bigint AS "graded_ms!"
           FROM attempt_gradings WHERE attempt_id = $1"#,
        id
    )
    .fetch_optional(&mut *connection)
    .await?;
    if before
        .as_ref()
        .is_some_and(|row| row.stopped_ms == stopped_ms)
    {
        return Ok(false);
    }
    drop_stale_overrides(connection, id).await?;
    let marked = mark(connection, id, stopped_ms, before.map(|row| row.graded_ms)).await?;
    record_grading(connection, id, stopped_ms).await?;
    tracing::info!(
        attempt = id,
        stopped_ms,
        items = marked.items,
        events = marked.events,
        "attempt graded"
    );
    Ok(true)
}

/// How much one marking wrote.
#[derive(Debug, Clone, Copy)]
pub struct Marked {
    /// Items marked.
    pub items: usize,
    /// Answer events written.
    pub events: usize,
}

/// Marks attempt `id`, whose time stopped at `stopped_ms`, by the key and
/// what the teacher decided, replaces its marks, writes its new answer
/// events and, once every mark is given, queues its first feedback; `graded_before` is when it was last graded, in milliseconds
/// since the epoch: answers not changed since then only get an event that
/// corrects their last one. The caller holds the attempt's row.
///
/// # Errors
///
/// Fails when the database fails or a stored exam does not read.
pub async fn mark(
    connection: &mut PgConnection,
    id: i64,
    stopped_ms: i64,
    graded_before: Option<i64>,
) -> Result<Marked, db::Error> {
    let sat = sat_attempt(connection, id).await?;
    let items = sat_items(&sat.sections);
    let answers = saved_answers(connection, id).await?;
    let teacher = teacher_marks(connection, id).await?;
    let by_subscales = writing::totals(connection, id, &sat, &answers).await?;
    let marks = mark_items(&items, &answers, sat.level, &teacher, &by_subscales);
    let moments = Moments {
        started: sat.started_ms,
        first_seen: first_seen(connection, id).await?,
        stopped: stopped_ms,
        graded_before,
    };
    let last = last_events(connection, id).await?;
    let events = answer_events(&items, &marks, &answers, &moments, &last);
    store_marks(connection, id, &marks).await?;
    store_events(connection, id, sat.student_id, &events).await?;
    if !sat.replaced {
        feedback::queue_first(connection, id, &sat).await?;
    }
    Ok(Marked {
        items: marks.len(),
        events: events.len(),
    })
}

/// Drops the teacher's marks of attempt `id`, of items and of subscales,
/// whose answer changed since.
async fn drop_stale_overrides(connection: &mut PgConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM mark_overrides o
         WHERE o.attempt_id = $1
           AND o.answer_revision IS DISTINCT FROM
               (SELECT a.revision FROM attempt_answers a
                WHERE a.attempt_id = o.attempt_id AND a.item_id = o.item_id)",
        id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM criterion_overrides o
         WHERE o.attempt_id = $1
           AND o.answer_revision IS DISTINCT FROM
               (SELECT a.revision FROM attempt_answers a
                WHERE a.attempt_id = o.attempt_id AND a.item_id = o.item_id)",
        id
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// What the teacher decided for attempt `id`.
async fn teacher_marks(connection: &mut PgConnection, id: i64) -> Result<Teacher, sqlx::Error> {
    let marks = sqlx::query!(
        "SELECT item_id, awarded FROM mark_overrides WHERE attempt_id = $1",
        id
    )
    .fetch_all(&mut *connection)
    .await?;
    let picks = sqlx::query_scalar!("SELECT item_id FROM choice_picks WHERE attempt_id = $1", id)
        .fetch_all(connection)
        .await?;
    Ok(Teacher {
        marks: (marks.into_iter())
            .map(|row| (row.item_id, row.awarded))
            .collect(),
        picks: picks.into_iter().collect(),
    })
}

/// The last answer event of each item of attempt `id`, by item.
async fn last_events(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, LastEvent>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (exam_item_id) exam_item_id AS "item_id!", id, correct
           FROM answer_events WHERE attempt_id = $1
           ORDER BY exam_item_id, id DESC"#,
        id
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| {
            let event = LastEvent {
                id: row.id,
                correct: row.correct,
            };
            (row.item_id, event)
        })
        .collect())
}

/// The items of `sections` in order.
fn sat_items(sections: &[Section]) -> Vec<SatItem<'_>> {
    (sections.iter())
        .flat_map(|section| {
            (section.items.iter()).map(|item| SatItem {
                id: item.id,
                section_id: section.id,
                item: &item.item,
            })
        })
        .collect()
}

/// Notes that the stop at `stopped_ms` of attempt `id` was graded now.
async fn record_grading(
    connection: &mut PgConnection,
    id: i64,
    stopped_ms: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO attempt_gradings (attempt_id, stopped_ms, graded_at)
         VALUES ($1, $2, clock_timestamp())
         ON CONFLICT (attempt_id) DO UPDATE
             SET stopped_ms = EXCLUDED.stopped_ms, graded_at = EXCLUDED.graded_at",
        id,
        stopped_ms
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// What an attempt is sat on.
pub(super) struct SatAttempt {
    /// Its student.
    pub(super) student_id: i64,
    /// The exam.
    pub(super) exam_id: i64,
    /// The exam's level.
    pub(super) level: Level,
    /// When it started, in milliseconds since the epoch.
    pub(super) started_ms: i64,
    /// The sections of the papers sat, with their keys.
    pub(super) sections: Vec<Section>,
    /// A reset replaced it: marked by the key for the record, but no AI
    /// job is queued for it.
    pub(super) replaced: bool,
}

/// The student, level, start and sections of the papers sat of attempt
/// `id`.
pub(super) async fn sat_attempt(
    connection: &mut PgConnection,
    id: i64,
) -> Result<SatAttempt, db::Error> {
    let row = sqlx::query!(
        r#"SELECT t.student_id, t.version_id, v.exam_id, v.level, a.papers,
                  (extract(epoch FROM t.started_at) * 1000)::bigint AS "started_ms!",
                  t.replaced_at IS NOT NULL AS "replaced!"
           FROM exam_attempts t
           JOIN exam_versions v ON v.id = t.version_id
           JOIN assignments a ON a.id = t.assignment_id
           WHERE t.id = $1"#,
        id
    )
    .fetch_one(&mut *connection)
    .await?;
    let level: Level = from_text(&row.level)?;
    let papers: Vec<Paper> = (row.papers.iter())
        .map(|paper| from_text(paper))
        .collect::<Result<_, _>>()?;
    let mut sections = load_sections(connection, row.version_id, level).await?;
    sections.retain(|section| papers.contains(&section.paper));
    Ok(SatAttempt {
        student_id: row.student_id,
        exam_id: row.exam_id,
        level,
        started_ms: row.started_ms,
        sections,
        replaced: row.replaced,
    })
}

/// The saved answers of attempt `id` by item.
pub(super) async fn saved_answers(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, Answer>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT item_id, answer,
                  (extract(epoch FROM answered_at) * 1000)::bigint AS "answered_ms!"
           FROM attempt_answers WHERE attempt_id = $1"#,
        id
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| {
            let answer = Answer {
                text: row.answer,
                answered_ms: row.answered_ms,
            };
            (row.item_id, answer)
        })
        .collect())
}

/// When each section of attempt `id` was first shown, by section.
async fn first_seen(
    connection: &mut PgConnection,
    id: i64,
) -> Result<HashMap<i64, i64>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT section_id, (extract(epoch FROM first_seen_at) * 1000)::bigint AS "seen_ms!"
           FROM attempt_sections_seen WHERE attempt_id = $1"#,
        id
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| (row.section_id, row.seen_ms))
        .collect())
}

/// Replaces the marks of attempt `id` with `marks`.
async fn store_marks(
    connection: &mut PgConnection,
    id: i64,
    marks: &[ItemMark],
) -> Result<(), db::Error> {
    sqlx::query!("DELETE FROM attempt_marks WHERE attempt_id = $1", id)
        .execute(&mut *connection)
        .await?;
    for mark in marks {
        let note = mark.note.map(serde_json::to_value).transpose()?;
        let choice = mark.choice.map(|role| match role {
            Role::Counts => "counts",
            Role::Extra => "extra",
            Role::Unchosen => "unchosen",
        });
        sqlx::query!(
            "INSERT INTO attempt_marks (attempt_id, item_id, awarded, by_key, max_marks, note,
                                        choice)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            id,
            mark.item_id,
            mark.awarded,
            mark.by_key,
            mark.max,
            note,
            choice
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Writes `events` of `student`'s attempt `id`, each at the moment its
/// answer last changed.
async fn store_events(
    connection: &mut PgConnection,
    id: i64,
    student: i64,
    events: &[AnswerEvent],
) -> Result<(), sqlx::Error> {
    for event in events {
        sqlx::query!(
            "INSERT INTO answer_events (student_id, exam_item_id, attempt_id, mode, answer,
                                        correct, response_ms, total_ms, answered_at, replaces)
             VALUES ($1, $2, $3, 'exam', $4, $5, $6, $7, to_timestamp($8::bigint / 1000.0), $9)",
            student,
            event.item_id,
            id,
            event.answer,
            event.correct,
            event.response_ms,
            event.total_ms,
            event.answered_ms,
            event.replaces
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Grades every attempt whose time stopped for good and whose stop was not
/// graded, each in a transaction of its own; how many it graded. An
/// attempt that fails is logged and the others go on.
///
/// # Errors
///
/// Fails when the attempts' times cannot be read.
pub async fn sweep(pool: &PgPool) -> Result<usize, db::Error> {
    let mut connection = pool.acquire().await?;
    let (times, now_ms) = times(&mut connection, Attempts::All).await?;
    let graded: HashMap<i64, i64> =
        sqlx::query!("SELECT attempt_id, stopped_ms FROM attempt_gradings")
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| (row.attempt_id, row.stopped_ms))
            .collect();
    drop(connection);
    let mut count = 0;
    for (id, time) in times {
        let due = due_stop(time, now_ms).is_some_and(|stop| graded.get(&id) != Some(&stop));
        if !due {
            continue;
        }
        match grade_one(pool, id).await {
            Ok(true) => count += 1,
            Ok(false) => {}
            Err(error) => tracing::error!(attempt = id, %error, "grading an attempt failed"),
        }
    }
    Ok(count)
}

/// Grades attempt `id` in a transaction of its own when it is due.
pub(super) async fn grade_one(pool: &PgPool, id: i64) -> Result<bool, db::Error> {
    let mut transaction = pool.begin().await?;
    let Some((time, now_ms)) = locked_time(&mut transaction, id, true).await? else {
        return Ok(false);
    };
    let graded = grade_if_due(&mut transaction, id, time, now_ms).await?;
    transaction.commit().await?;
    Ok(graded)
}

/// Sweeps now and every [`SWEEP_EVERY`] for as long as the server runs; a
/// failed sweep is logged and the next one tries again.
pub async fn sweep_forever(pool: PgPool) {
    let mut ticks = tokio::time::interval(SWEEP_EVERY);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        match sweep(&pool).await {
            Ok(0) => {}
            Ok(count) => tracing::info!(count, "the sweep graded attempts"),
            Err(error) => tracing::error!(%error, "the grading sweep failed"),
        }
    }
}
