//! Reading what the reports need from the database: the attempt reviewed,
//! its peers (the other attempts of its test and the attempts of other
//! tests that share questions with it by content), their items, events,
//! first views and marks, their Listening (`listening::load`); and the
//! parts finished and not reviewed of a test, for `inbox`. The same tables
//! `export.sh` exported.

use std::collections::{BTreeMap, HashMap};

use sqlx::PgConnection;

use super::{
    Data, Item, Mark,
    clock::place,
    finished::{Reviewed, finished, unreviewed},
    listening,
    saves::Revision,
};
use crate::{
    attempts::{
        ledger::{Attempts, times},
        time::Time,
    },
    db,
    integrity::read::{Kinds, Scope, events_of},
};

/// The attempt `attempt` and its peers, with the attempt's saved answers
/// and their saves.
///
/// Peers are the other attempts of its test and every attempt of another
/// test whose exam has a question with the same content without the id,
/// as the skill's export gathered them by hand.
///
/// # Errors
///
/// Fails when the database fails or a stored event does not read.
pub async fn load(connection: &mut PgConnection, attempt: i64) -> Result<Data, db::Error> {
    let pairs = peer_ids(connection, attempt).await?;
    let mut data = fill(connection, &pairs, attempt).await?;
    let answers = sqlx::query!(
        "SELECT item_id, answer FROM attempt_answers WHERE attempt_id = $1",
        attempt
    )
    .fetch_all(&mut *connection)
    .await?;
    data.answers = (answers.into_iter())
        .map(|row| (row.item_id, row.answer))
        .collect();
    let saves = sqlx::query!(
        r#"SELECT item_id, pos, del, ins, (extract(epoch FROM at) * 1000)::bigint AS "at!"
           FROM answer_revisions WHERE attempt_id = $1 ORDER BY item_id, revision"#,
        attempt
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in saves {
        let save = Revision::from_row(row.at, row.pos, row.del, row.ins);
        data.revisions.entry(row.item_id).or_default().push(save);
    }
    Ok(data)
}

/// Every current attempt of test `test` and their peers, for a review of
/// the whole test: the attempts of other tests whose exam has a question
/// with the same content as one of the test's, without the id. The
/// attempt reviewed is none (0): set [`Data::attempt`] to each attempt of
/// the test in turn. No saved answers.
///
/// # Errors
///
/// Fails when the database fails or a stored event does not read.
pub async fn load_test(connection: &mut PgConnection, test: i64) -> Result<Data, db::Error> {
    let pairs = test_peer_ids(connection, test).await?;
    fill(connection, &pairs, 0).await
}

/// The items, events, first views and marks of the attempts `pairs` (id
/// and test), `attempt` the one reviewed.
async fn fill(
    connection: &mut PgConnection,
    pairs: &[(i64, i64)],
    attempt: i64,
) -> Result<Data, db::Error> {
    let ids: Vec<i64> = pairs.iter().map(|(id, _)| *id).collect();
    let mut data = Data {
        attempt,
        ..Data::default()
    };
    read_items(connection, &ids, &mut data).await?;
    for &(id, test) in pairs {
        data.attempts.entry(id).or_default().test_id = test;
        let events = events_of(connection, Scope::Attempt(id), Kinds::All).await?;
        let placed = events.get(&id).map_or_else(Vec::new, |list| place(list));
        data.attempts.entry(id).or_default().events = placed;
    }
    read_marks(connection, &ids, &mut data).await?;
    listening::load::read(connection, &ids, &mut data).await?;
    Ok(data)
}

/// The current attempts of test `test` and of the other tests sharing a
/// question with it by content: id and test.
async fn test_peer_ids(
    connection: &mut PgConnection,
    test: i64,
) -> Result<Vec<(i64, i64)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"WITH mine AS (
               SELECT DISTINCT i.content - 'id' AS content
               FROM exam_attempts a
               JOIN exam_sections s ON s.version_id = a.version_id
               JOIN exam_items i ON i.section_id = s.id
               WHERE a.assignment_id = $1 AND a.replaced_at IS NULL)
           SELECT a.id AS "id!", a.assignment_id AS "test!" FROM exam_attempts a
           WHERE a.assignment_id = $1 AND a.replaced_at IS NULL
           UNION
           SELECT a.id, a.assignment_id FROM exam_attempts a
           JOIN exam_sections s ON s.version_id = a.version_id
           JOIN exam_items i ON i.section_id = s.id
           WHERE i.content - 'id' IN (SELECT content FROM mine) AND a.replaced_at IS NULL
           ORDER BY 1"#,
        test
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.test)).collect())
}

/// The attempt and its peers, the attempt included: id and test.
async fn peer_ids(
    connection: &mut PgConnection,
    attempt: i64,
) -> Result<Vec<(i64, i64)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"WITH mine AS (
               SELECT i.content - 'id' AS content
               FROM exam_attempts a
               JOIN exam_sections s ON s.version_id = a.version_id
               JOIN exam_items i ON i.section_id = s.id
               WHERE a.id = $1)
           SELECT a.id AS "id!", a.assignment_id AS "test!" FROM exam_attempts a
           WHERE a.assignment_id = (SELECT assignment_id FROM exam_attempts WHERE id = $1)
             AND (a.replaced_at IS NULL OR a.id = $1)
           UNION
           SELECT a.id, a.assignment_id FROM exam_attempts a
           JOIN exam_sections s ON s.version_id = a.version_id
           JOIN exam_items i ON i.section_id = s.id
           WHERE i.content - 'id' IN (SELECT content FROM mine)
             AND (a.replaced_at IS NULL OR a.id = $1)
           ORDER BY 1"#,
        attempt
    )
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().map(|row| (row.id, row.test)).collect())
}

/// The items, the parts' titles and texts of the attempts `ids`.
async fn read_items(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT a.id AS attempt_id, s.id AS section_id, s.title, s.skill,
                  i.id AS item_id, i.position, i.content, (i.content - 'id')::text AS "key!"
           FROM exam_attempts a
           JOIN exam_sections s ON s.version_id = a.version_id
           JOIN exam_items i ON i.section_id = s.id
           WHERE a.id = ANY($1)
           ORDER BY a.id, s.position, i.position"#,
        ids
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in rows {
        let attempt = data.attempts.entry(row.attempt_id).or_default();
        attempt.items.push(row.item_id);
        data.items.entry(row.item_id).or_insert(Item {
            section_id: row.section_id,
            position: row.position,
            title: row.title,
            skill: row.skill,
            key: row.key,
            content: row.content,
        });
    }
    let sections = sqlx::query!(
        r#"SELECT DISTINCT s.id, s.title, s.stimulus->>'text' AS text
           FROM exam_attempts a JOIN exam_sections s ON s.version_id = a.version_id
           WHERE a.id = ANY($1)"#,
        ids
    )
    .fetch_all(connection)
    .await?;
    for section in sections {
        data.titles.insert(section.id, section.title);
        if let Some(text) = section.text {
            data.texts.insert(section.id, text);
        }
    }
    Ok(())
}

/// The first views and the marks of the attempts `ids`.
async fn read_marks(
    connection: &mut PgConnection,
    ids: &[i64],
    data: &mut Data,
) -> Result<(), sqlx::Error> {
    let seen = sqlx::query!(
        r#"SELECT attempt_id, section_id,
                  (extract(epoch FROM first_seen_at) * 1000)::bigint AS "at!"
           FROM attempt_sections_seen WHERE attempt_id = ANY($1)"#,
        ids
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in seen {
        let attempt = data.attempts.entry(row.attempt_id).or_default();
        attempt.seen.insert(row.section_id, row.at);
    }
    let marks = sqlx::query!(
        "SELECT attempt_id, item_id, awarded, max_marks, by_key
         FROM attempt_marks WHERE attempt_id = ANY($1)",
        ids
    )
    .fetch_all(connection)
    .await?;
    for row in marks {
        let mark = Mark {
            awarded: row.awarded,
            max: row.max_marks,
            by_key: row.by_key,
        };
        let attempt = data.attempts.entry(row.attempt_id).or_default();
        attempt.marks.insert(row.item_id, mark);
    }
    Ok(())
}

/// A part finished and not reviewed.
#[derive(Clone, Debug)]
pub struct Unreviewed {
    /// The student.
    pub student_id: i64,
    /// The student's username.
    pub username: String,
    /// The part.
    pub section_id: i64,
    /// Its title.
    pub title: String,
    /// When it was finished, in milliseconds since the epoch.
    pub finished_at: i64,
}

/// What a test's attempts are: student and username by attempt, and the
/// part and its title of each item.
struct TestShape {
    /// Attempt to student and username.
    students: BTreeMap<i64, (i64, String)>,
    /// Item to its part.
    section_of: HashMap<i64, i64>,
    /// Part to its title.
    titles: HashMap<i64, String>,
}

/// The parts of test `test` finished and not reviewed, by student, in the
/// order they were finished.
///
/// # Errors
///
/// Fails when the database fails or a stored event does not read.
pub async fn unreviewed_parts(
    connection: &mut PgConnection,
    test: i64,
) -> Result<Vec<Unreviewed>, db::Error> {
    let shape = test_shape(connection, test).await?;
    let events = events_of(connection, Scope::Test(test), Kinds::All).await?;
    let (times, _) = times(connection, Attempts::OfTest(test)).await?;
    let reviews = reviews_of(connection, test).await?;
    let mut parts = Vec::new();
    for (attempt, (student_id, username)) in &shape.students {
        let placed = events
            .get(attempt)
            .map_or_else(Vec::new, |list| place(list));
        let handed_in = match times.get(attempt) {
            Some(Time::Stopped {
                at_ms,
                waiting_minutes: 0,
                ..
            }) => Some(*at_ms),
            _ => None,
        };
        let done = finished(&placed, &shape.section_of, handed_in);
        let mine = reviews.get(attempt).map_or(&[][..], Vec::as_slice);
        parts.extend(unreviewed(&done, mine).into_iter().map(|part| {
            Unreviewed {
                student_id: *student_id,
                username: username.clone(),
                section_id: part.section_id,
                title: shape
                    .titles
                    .get(&part.section_id)
                    .cloned()
                    .unwrap_or_default(),
                finished_at: part.at,
            }
        }));
    }
    Ok(parts)
}

/// The students, items and parts of test `test`'s attempts.
async fn test_shape(connection: &mut PgConnection, test: i64) -> Result<TestShape, sqlx::Error> {
    let students = sqlx::query!(
        "SELECT a.id, a.student_id, u.username
         FROM exam_attempts a JOIN users u ON u.id = a.student_id
         WHERE a.assignment_id = $1 AND a.replaced_at IS NULL",
        test
    )
    .fetch_all(&mut *connection)
    .await?;
    let items = sqlx::query!(
        "SELECT DISTINCT i.id, i.section_id, s.title
         FROM exam_attempts a
         JOIN exam_sections s ON s.version_id = a.version_id
         JOIN exam_items i ON i.section_id = s.id
         WHERE a.assignment_id = $1",
        test
    )
    .fetch_all(connection)
    .await?;
    let mut shape = TestShape {
        students: (students.into_iter())
            .map(|row| (row.id, (row.student_id, row.username)))
            .collect(),
        section_of: HashMap::new(),
        titles: HashMap::new(),
    };
    for item in items {
        shape.section_of.insert(item.id, item.section_id);
        shape.titles.insert(item.section_id, item.title);
    }
    Ok(shape)
}

/// The reviews not undone of test `test`'s attempts, by attempt.
async fn reviews_of(
    connection: &mut PgConnection,
    test: i64,
) -> Result<HashMap<i64, Vec<Reviewed>>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.attempt_id, r.section_id, (extract(epoch FROM r.at) * 1000)::bigint AS "at!"
           FROM integrity_reviews r JOIN exam_attempts a ON a.id = r.attempt_id
           WHERE a.assignment_id = $1 AND r.undone_at IS NULL"#,
        test
    )
    .fetch_all(connection)
    .await?;
    let mut by_attempt: HashMap<i64, Vec<Reviewed>> = HashMap::new();
    for row in rows {
        by_attempt
            .entry(row.attempt_id)
            .or_default()
            .push(Reviewed {
                section_id: row.section_id,
                at: row.at,
            });
    }
    Ok(by_attempt)
}
