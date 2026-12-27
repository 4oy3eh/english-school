//! Where the key check of a test stands for each work, for
//! `pipeline_status`: checked, and how many proposals on the work's
//! answers wait for the teacher.

use std::collections::{HashMap, HashSet};

use sqlx::PgConnection;

use crate::{
    grading::normalize,
    results::{
        proposals::{proposals_of, wrong_gaps},
        work::Work,
    },
};

/// The key checks and proposals of one test.
pub struct KeyState {
    /// The last check not undone, ms since the epoch.
    checked_ms: Option<i64>,
    /// The stop each attempt's marks are of, ms since the epoch.
    stops: HashMap<i64, i64>,
    /// The line of each item the test's attempts sat.
    lines: HashMap<i64, i64>,
    /// The waiting proposals: line and normalised answer.
    waiting: HashSet<(i64, String)>,
}

impl KeyState {
    /// The state of test `test`.
    ///
    /// # Errors
    ///
    /// Fails when the database fails.
    pub async fn of_test(connection: &mut PgConnection, test: i64) -> Result<Self, sqlx::Error> {
        let checked_ms = sqlx::query_scalar!(
            "SELECT (extract(epoch FROM max(at)) * 1000)::bigint FROM key_checks
             WHERE assignment_id = $1 AND undone_at IS NULL",
            test
        )
        .fetch_one(&mut *connection)
        .await?;
        let stops = sqlx::query!(
            "SELECT g.attempt_id, g.stopped_ms FROM attempt_gradings g
             JOIN exam_attempts t ON t.id = g.attempt_id
             WHERE t.assignment_id = $1 AND t.replaced_at IS NULL",
            test
        )
        .fetch_all(&mut *connection)
        .await?;
        let lines = sqlx::query!(
            r#"SELECT i.id, COALESCE(i.lineage, i.id) AS "line!" FROM exam_items i
               JOIN exam_sections s ON s.id = i.section_id
               WHERE s.version_id IN
                   (SELECT version_id FROM exam_attempts
                    WHERE assignment_id = $1 AND replaced_at IS NULL)"#,
            test
        )
        .fetch_all(&mut *connection)
        .await?;
        let waiting = (proposals_of(connection, test).await?.into_iter())
            .filter(|proposal| proposal.status == "waiting")
            .map(|proposal| (proposal.line, proposal.normalized))
            .collect();
        Ok(Self {
            checked_ms,
            stops: (stops.into_iter())
                .map(|row| (row.attempt_id, row.stopped_ms))
                .collect(),
            lines: lines.into_iter().map(|row| (row.id, row.line)).collect(),
            waiting,
        })
    }

    /// Whether the key gaps of `work` (attempt `attempt`) were checked, and
    /// how many of its wrong answers have a proposal waiting. A work not
    /// marked is not checked; a marked work with no wrong gap answer is;
    /// otherwise a check must come after the stop its marks are of.
    #[must_use]
    pub fn of_work(&self, attempt: i64, work: &Work) -> (bool, u32) {
        if !work.marked {
            return (false, 0);
        }
        let wrong = wrong_gaps(work);
        let after_stop = match (self.checked_ms, self.stops.get(&attempt)) {
            (Some(checked), Some(stop)) => checked >= *stop,
            _ => false,
        };
        let waiting = (wrong.iter())
            .filter(|gap| {
                self.lines
                    .get(&gap.item_id)
                    .is_some_and(|line| self.waiting.contains(&(*line, normalize(&gap.answer))))
            })
            .count();
        (
            wrong.is_empty() || after_stop,
            u32::try_from(waiting).unwrap_or(u32::MAX),
        )
    }
}
