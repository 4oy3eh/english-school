//! What screening reads besides the timeline's [`Data`]: every attempt's
//! saved answers and saves (`answer_revisions`), and who each attempt is.

use std::collections::HashMap;

use sqlx::PgConnection;

use super::super::Data;

/// One save of an answer: a splice in code points (`answer_revisions`).
#[derive(Clone, Debug)]
pub struct Revision {
    /// When the server stored it, in milliseconds since the epoch.
    pub at: i64,
    /// Where the change starts.
    pub pos: usize,
    /// Code points removed there.
    pub del: usize,
    /// Text put there.
    pub ins: String,
}

/// Every attempt's answers, saves and student.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// The saved answers, by attempt, then by item.
    pub answers: HashMap<i64, HashMap<i64, String>>,
    /// The saves of each answer in order, by attempt and item: every
    /// question's, and the Writing texts of the test's own attempts.
    pub revisions: HashMap<(i64, i64), Vec<Revision>>,
    /// The student id and username of each attempt.
    pub students: HashMap<i64, (i64, String)>,
}

impl Extra {
    /// The saved answer of `attempt` to `item`; empty when none.
    #[must_use]
    pub fn answer(&self, attempt: i64, item: i64) -> &str {
        (self.answers.get(&attempt))
            .and_then(|answers| answers.get(&item))
            .map_or("", String::as_str)
    }

    /// The saves of `attempt` to `item`, in order.
    #[must_use]
    pub fn saves(&self, attempt: i64, item: i64) -> &[Revision] {
        self.revisions
            .get(&(attempt, item))
            .map_or(&[], Vec::as_slice)
    }
}

/// The answers, saves and students of every attempt of `data`; the
/// Writing saves only of test `test`'s attempts (only they are screened).
///
/// # Errors
///
/// Fails when the database fails.
pub async fn load_extra(
    connection: &mut PgConnection,
    data: &Data,
    test: i64,
) -> Result<Extra, sqlx::Error> {
    let ids: Vec<i64> = data.attempts.keys().copied().collect();
    let mut extra = Extra::default();
    let answers = sqlx::query!(
        "SELECT attempt_id, item_id, answer FROM attempt_answers WHERE attempt_id = ANY($1)",
        &ids
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in answers {
        let of_attempt = extra.answers.entry(row.attempt_id).or_default();
        of_attempt.insert(row.item_id, row.answer);
    }
    let saves = sqlx::query!(
        r#"SELECT r.attempt_id, r.item_id, r.pos, r.del, r.ins,
                  (extract(epoch FROM r.at) * 1000)::bigint AS "at!"
           FROM answer_revisions r
           JOIN exam_attempts a ON a.id = r.attempt_id
           JOIN exam_items i ON i.id = r.item_id
           JOIN exam_sections s ON s.id = i.section_id
           WHERE r.attempt_id = ANY($1) AND (s.skill <> 'writing' OR a.assignment_id = $2)
           ORDER BY r.attempt_id, r.item_id, r.revision"#,
        &ids,
        test
    )
    .fetch_all(&mut *connection)
    .await?;
    for row in saves {
        let save = Revision {
            at: row.at,
            pos: usize::try_from(row.pos).unwrap_or(0),
            del: usize::try_from(row.del).unwrap_or(0),
            ins: row.ins,
        };
        let key = (row.attempt_id, row.item_id);
        extra.revisions.entry(key).or_default().push(save);
    }
    let students = sqlx::query!(
        "SELECT a.id, a.student_id, u.username
         FROM exam_attempts a JOIN users u ON u.id = a.student_id
         WHERE a.id = ANY($1)",
        &ids
    )
    .fetch_all(connection)
    .await?;
    extra.students = (students.into_iter())
        .map(|row| (row.id, (row.student_id, row.username)))
        .collect();
    Ok(extra)
}

/// The answer after each save of `saves`, replayed from an empty text.
#[must_use]
pub fn replay(saves: &[Revision]) -> Vec<String> {
    let mut text: Vec<char> = Vec::new();
    let mut after = Vec::with_capacity(saves.len());
    for save in saves {
        let start = save.pos.min(text.len());
        let end = (start + save.del).min(text.len());
        text.splice(start..end, save.ins.chars());
        after.push(text.iter().collect());
    }
    after
}
