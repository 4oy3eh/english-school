//! What the app does with the result of a job of a kind it knows, inside
//! the transaction that finishes the job: [`accept`] checks the result
//! before it is stored, [`done`] passes it on once it is. A kind it does
//! not know is stored as it came. The kinds: `writing.grade` (step 4.2a),
//! `attempt.feedback` (step 4.2b) and `item.explain` (step 4.3).

use serde_json::Value;
use sqlx::PgConnection;

use crate::{
    db, explanations,
    results::{feedback, feedback_prompt, writing},
};

/// `result` of job `job` of `kind` as it is stored, or why it is refused:
/// a `writing.grade` result must have the shape of its text's scale, an
/// `attempt.feedback` result the skills of its work, an `item.explain`
/// result three texts within the length its job asked for.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn accept(
    connection: &mut PgConnection,
    job: i64,
    kind: &str,
    result: &Value,
) -> Result<Result<Value, String>, db::Error> {
    match kind {
        writing::KIND => writing::check_result(connection, job, result).await,
        feedback_prompt::KIND => feedback::check_result(connection, job, result).await,
        explanations::prompt::KIND => explanations::check_result(connection, job, result).await,
        _ => Ok(Ok(result.clone())),
    }
}

/// Passes on the stored result of job `job` of `kind`: a marked text marks
/// its attempt again.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn done(connection: &mut PgConnection, job: i64, kind: &str) -> Result<(), db::Error> {
    match kind {
        writing::KIND => writing::on_done(connection, job).await,
        _ => Ok(()),
    }
}
