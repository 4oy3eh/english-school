//! Integration tests of grading as a job (step 3.3b): a submit grades the
//! attempt before the student hears back, the sweep grades an attempt
//! whose time ran out once the saves on the way are in, a run twice grades
//! once, and a reopened attempt is graded again. The marking rules are
//! unit-tested in `src/grading/`, the marks and events in
//! `src/results/marks_tests.rs`.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use attempt_fixture::{Started, item_id, reopen, save, send, start};
use axum::http::StatusCode;
use common::App;
use server::{attempts::ledger::locked_time, db, results};

/// The marks of the item asking `prompt`: given and maximum.
async fn marks(
    app: &App,
    started: &Started,
    prompt: &str,
) -> Result<(Option<f64>, f64), db::Error> {
    Ok(sqlx::query_as(
        "SELECT awarded, max_marks FROM attempt_marks WHERE attempt_id = $1 AND item_id = $2",
    )
    .bind(started.attempt)
    .bind(item_id(started, prompt)?)
    .fetch_one(app.database.pool())
    .await?)
}

/// The attempt's answer events in order: item, answer and correct.
async fn events(app: &App, started: &Started) -> Result<Vec<(i64, String, bool)>, db::Error> {
    Ok(sqlx::query_as(
        "SELECT exam_item_id, answer, correct FROM answer_events
         WHERE attempt_id = $1 AND mode = 'exam' ORDER BY id",
    )
    .bind(started.attempt)
    .fetch_all(app.database.pool())
    .await?)
}

/// Moves the attempt's start back by `interval`, as if that much time
/// passed.
async fn age(app: &App, started: &Started, interval: &str) -> Result<(), db::Error> {
    sqlx::query("UPDATE exam_attempts SET started_at = started_at - $2::interval WHERE id = $1")
        .bind(started.attempt)
        .bind(interval)
        .execute(app.database.pool())
        .await?;
    Ok(())
}

/// The answers of the submit tests: right, right, partial, writing, blank.
const ANSWERS: [(&str, &str); 5] = [
    ("What does the sign say?", "B"),
    ("The shop opens on ___.", "tuesday"),
    ("There is a lot of ___.", "competing"),
    ("Write 25 words.", "Dear Ann, see you on Tuesday."),
    ("Ann talks about", " "),
];

/// Starts the test, saves [`ANSWERS`] and submits.
async fn answer_and_submit(app: &App) -> Result<Started, db::Error> {
    let started = start(app).await?;
    for (prompt, answer) in ANSWERS {
        save(app, &started, prompt, answer, 1).await?;
    }
    let status = send(app, &started, "POST", "submit", None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(started)
}

#[tokio::test]
async fn a_submit_grades_every_item_of_the_papers_sat() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM attempt_marks WHERE attempt_id = $1")
        .bind(started.attempt)
        .fetch_one(app.database.pool())
        .await?;
    assert_eq!(count, 12, "every item of both papers");
    let expected = [
        ("What does the sign say?", Some(1.0), 1.0),
        ("There is a lot of ___.", Some(1.0), 2.0),
        ("Who likes tea?", Some(0.0), 1.0),
        // Writing waits for its marks: A2 Key's scale, 3 subscales of 5.
        ("Write 25 words.", None, 15.0),
    ];
    for (prompt, awarded, max) in expected {
        assert_eq!(
            marks(&app, &started, prompt).await?,
            (awarded, max),
            "{prompt}"
        );
    }
    // The only optional task of its part counts.
    let choice: Option<String> = sqlx::query_scalar(
        "SELECT choice FROM attempt_marks WHERE attempt_id = $1 AND item_id = $2",
    )
    .bind(started.attempt)
    .bind(item_id(&started, "Write 25 words.")?)
    .fetch_one(app.database.pool())
    .await?;
    assert_eq!(choice.as_deref(), Some("counts"));
    app.stop().await
}

#[tokio::test]
async fn a_submit_writes_an_event_per_answer_marked_by_the_key() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    // Not the writing, not the blank; a partial answer is not correct.
    let mut expected = Vec::new();
    for ((prompt, answer), correct) in ANSWERS.into_iter().zip([true, true, false]) {
        expected.push((item_id(&started, prompt)?, answer.to_owned(), correct));
    }
    let mut written = events(&app, &started).await?;
    written.sort_unstable();
    assert_eq!(written, expected);
    app.stop().await
}

#[tokio::test]
async fn a_grading_run_twice_grades_once() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    save(&app, &started, "What does the sign say?", "B", 1).await?;
    assert_eq!(
        send(&app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    let graded_at = || {
        sqlx::query_scalar::<_, String>(
            "SELECT graded_at::text FROM attempt_gradings WHERE attempt_id = $1",
        )
        .bind(started.attempt)
        .fetch_one(app.database.pool())
    };
    let first = graded_at().await?;

    assert_eq!(results::sweep(app.database.pool()).await?, 0);
    // Past the sweep's own filter: the grading itself sees the stop graded.
    let mut transaction = app.database.pool().begin().await?;
    let (time, now_ms) = locked_time(&mut transaction, started.attempt, true)
        .await?
        .ok_or("no attempt")?;
    let again = results::grade_if_due(&mut transaction, started.attempt, time, now_ms).await?;
    transaction.commit().await?;
    assert!(!again);
    assert_eq!(graded_at().await?, first);
    assert_eq!(events(&app, &started).await?.len(), 1);
    app.stop().await
}

#[tokio::test]
async fn the_sweep_grades_a_time_up_once_the_saves_on_the_way_are_in() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    save(&app, &started, "What does the sign say?", "B", 1).await?;
    assert_eq!(
        results::sweep(app.database.pool()).await?,
        0,
        "still running"
    );

    // The 95 minutes ran out 5 s ago: a save may still be on the way.
    age(&app, &started, "95 minutes 5 seconds").await?;
    assert_eq!(
        results::sweep(app.database.pool()).await?,
        0,
        "in the grace"
    );
    age(&app, &started, "10 seconds").await?;
    assert_eq!(results::sweep(app.database.pool()).await?, 1);
    assert_eq!(results::sweep(app.database.pool()).await?, 0);
    assert_eq!(
        marks(&app, &started, "What does the sign say?").await?,
        (Some(1.0), 1.0)
    );
    assert_eq!(events(&app, &started).await?.len(), 1);
    app.stop().await
}

#[tokio::test]
async fn a_reopened_attempt_is_graded_again_with_events_for_changed_answers()
-> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    save(&app, &started, "What does the sign say?", "A", 1).await?;
    save(&app, &started, "The shop opens on ___.", "Tuesday", 1).await?;
    assert_eq!(
        send(&app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    assert_eq!(
        marks(&app, &started, "What does the sign say?").await?,
        (Some(0.0), 1.0)
    );

    reopen(&app, &started).await?;
    save(&app, &started, "What does the sign say?", "B", 2).await?;
    assert_eq!(
        send(&app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );

    assert_eq!(
        marks(&app, &started, "What does the sign say?").await?,
        (Some(1.0), 1.0)
    );
    let sign = item_id(&started, "What does the sign say?")?;
    let shop = item_id(&started, "The shop opens on ___.")?;
    let mut first_two = events(&app, &started).await?;
    let last = first_two.pop();
    first_two.sort_unstable();
    assert_eq!(
        first_two,
        [
            (sign, "A".to_owned(), false),
            (shop, "Tuesday".to_owned(), true)
        ]
    );
    assert_eq!(last, Some((sign, "B".to_owned(), true)));
    app.stop().await
}
