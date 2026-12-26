//! Integration tests of answer revisions (step 3.5a): every save of an
//! answer logged as one splice that replays to the stored answer, a late
//! lower revision that adds no row, the caps of an attempt's log, and the
//! table append-only except for the retention function. The splices
//! themselves are unit-tested in `src/attempts/splice_tests.rs`.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use attempt_fixture::{Started, item_id, save, start};
use common::App;
use server::{
    attempts::splice::{Splice, apply},
    db,
};

/// The made-up exam's Writing item.
const WRITING: &str = "Write 25 words.";

/// The revisions of the attempt's `item` in order: revision and splice.
async fn revisions(
    app: &App,
    started: &Started,
    item: i64,
) -> Result<Vec<(i32, Splice)>, db::Error> {
    let rows: Vec<(i32, i32, i32, String)> = sqlx::query_as(
        "SELECT revision, pos, del, ins FROM answer_revisions
         WHERE attempt_id = $1 AND item_id = $2 ORDER BY revision",
    )
    .bind(started.attempt)
    .bind(item)
    .fetch_all(app.database.pool())
    .await?;
    rows.into_iter()
        .map(|(revision, pos, del, ins)| {
            let splice = Splice {
                pos: usize::try_from(pos)?,
                del: usize::try_from(del)?,
                ins,
            };
            Ok((revision, splice))
        })
        .collect()
}

/// The stored answer of the attempt's `item`.
async fn stored(app: &App, started: &Started, item: i64) -> Result<String, db::Error> {
    let answer = sqlx::query_scalar(
        "SELECT answer FROM attempt_answers WHERE attempt_id = $1 AND item_id = $2",
    )
    .bind(started.attempt)
    .bind(item)
    .fetch_one(app.database.pool())
    .await?;
    Ok(answer)
}

/// The text the revisions give, replayed from an empty one.
fn replay(revisions: &[(i32, Splice)]) -> Result<String, db::Error> {
    let mut text = String::new();
    for (revision, splice) in revisions {
        text = apply(&text, splice).ok_or(format!("revision {revision} does not fit"))?;
    }
    Ok(text)
}

/// Rows of the attempt's log.
async fn count(app: &App, started: &Started) -> Result<i64, db::Error> {
    let rows = sqlx::query_scalar("SELECT count(*) FROM answer_revisions WHERE attempt_id = $1")
        .bind(started.attempt)
        .fetch_one(app.database.pool())
        .await?;
    Ok(rows)
}

#[tokio::test]
async fn every_save_replays_to_the_stored_answer() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let texts = [
        "Dear Ann",
        "Dear Ann, я пишу",
        "Dear Ann, я пишу 👍 from Kyiv",
        "Dear Ann,\n\nI write 👍 from Kyiv",
        "I write 👍 from Kyiv",
    ];
    for (revision, text) in (1..).zip(texts) {
        save(&app, &started, WRITING, text, revision).await?;
    }
    let item = item_id(&started, WRITING)?;
    let log = revisions(&app, &started, item).await?;
    let numbers: Vec<i32> = log.iter().map(|(revision, _)| *revision).collect();
    assert_eq!(numbers, vec![1, 2, 3, 4, 5]);
    assert_eq!(replay(&log)?, stored(&app, &started, item).await?);
    assert_eq!(replay(&log)?, "I write 👍 from Kyiv");
    // Every item is logged, not only Writing.
    save(&app, &started, "What does the sign say?", "B", 1).await?;
    assert_eq!(count(&app, &started).await?, 6);
    app.stop().await
}

#[tokio::test]
async fn a_late_lower_or_unchanged_save_adds_no_row() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    save(&app, &started, WRITING, "first", 1).await?;
    save(&app, &started, WRITING, "first and third", 3).await?;
    // Revision 2 arrives after 3: the answer and the log stay as they are.
    save(&app, &started, WRITING, "first and", 2).await?;
    // The same text again changes nothing in the log.
    save(&app, &started, WRITING, "first and third", 4).await?;
    let item = item_id(&started, WRITING)?;
    let log = revisions(&app, &started, item).await?;
    let numbers: Vec<i32> = log.iter().map(|(revision, _)| *revision).collect();
    assert_eq!(numbers, vec![1, 3]);
    assert_eq!(replay(&log)?, stored(&app, &started, item).await?);
    app.stop().await
}

#[tokio::test]
async fn past_the_row_cap_the_answer_still_saves() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let other = item_id(&started, "What does the sign say?")?;
    sqlx::query(
        "INSERT INTO answer_revisions (attempt_id, item_id, revision, at, pos, del, ins)
         SELECT $1, $2, n, now(), 0, 0, '' FROM generate_series(1, 20000) AS n",
    )
    .bind(started.attempt)
    .bind(other)
    .execute(app.database.pool())
    .await?;
    save(&app, &started, WRITING, "still saved", 1).await?;
    let item = item_id(&started, WRITING)?;
    assert_eq!(stored(&app, &started, item).await?, "still saved");
    assert_eq!(count(&app, &started).await?, 20_000);
    app.stop().await
}

#[tokio::test]
async fn past_the_text_cap_the_answer_still_saves() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let other = item_id(&started, "What does the sign say?")?;
    sqlx::query(
        "INSERT INTO answer_revisions (attempt_id, item_id, revision, at, pos, del, ins)
         VALUES ($1, $2, 1, now(), 0, 0, repeat('x', 4 * 1024 * 1024))",
    )
    .bind(started.attempt)
    .bind(other)
    .execute(app.database.pool())
    .await?;
    save(&app, &started, WRITING, "still saved", 1).await?;
    save(&app, &started, WRITING, "still saved twice", 2).await?;
    let item = item_id(&started, WRITING)?;
    assert_eq!(stored(&app, &started, item).await?, "still saved twice");
    assert_eq!(revisions(&app, &started, item).await?, vec![]);
    app.stop().await
}

#[tokio::test]
async fn revisions_are_append_only_except_for_retention() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    save(&app, &started, WRITING, "kept", 1).await?;
    save(&app, &started, WRITING, "kept text", 2).await?;
    let pool = app.database.pool();
    let update = sqlx::query("UPDATE answer_revisions SET ins = ''")
        .execute(pool)
        .await;
    assert!(update.is_err(), "a revision is never changed");
    let delete = sqlx::query("DELETE FROM answer_revisions")
        .execute(pool)
        .await;
    assert!(delete.is_err(), "a revision is removed only by retention");
    let retention = "SELECT delete_answer_revisions(now() + $1::interval)";
    // The setting is on for the retention's own delete only: right after
    // it, in the same transaction, a plain delete is refused again.
    let mut transaction = pool.begin().await?;
    let none: i64 = sqlx::query_scalar(retention)
        .bind("-1 day")
        .fetch_one(&mut *transaction)
        .await?;
    assert_eq!(none, 0, "an attempt started after the cut-off is kept");
    let delete = sqlx::query("DELETE FROM answer_revisions")
        .execute(&mut *transaction)
        .await;
    assert!(
        delete.is_err(),
        "the retention's setting does not outlive it"
    );
    transaction.rollback().await?;
    let deleted: i64 = sqlx::query_scalar(retention)
        .bind("1 minute")
        .fetch_one(pool)
        .await?;
    assert_eq!(deleted, 2, "every revision of the attempt");
    save(&app, &started, WRITING, "kept text again", 3).await?;
    let delete = sqlx::query("DELETE FROM answer_revisions")
        .execute(pool)
        .await;
    assert!(delete.is_err(), "retention leaves the table append-only");
    app.stop().await
}
