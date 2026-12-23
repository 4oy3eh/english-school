//! Integration tests of the teacher's results (step 3.3c): a test's table,
//! a student's work, marks set by hand that a regrade keeps while the
//! answer stays, the events they correct, the "choose one" switch, the
//! CSV, and the sums by skill with the Cambridge scale (step 3.3d). The marks and events as pure functions are tested in
//! `src/results/marks_tests.rs`.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use attempt_fixture::{Started, item_id, reopen, save, send, start};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::db;

/// The answers: right, partial (1 of 2), writing.
const ANSWERS: [(&str, &str); 3] = [
    ("What does the sign say?", "B"),
    ("There is a lot of ___.", "competing"),
    ("Write 25 words.", "Dear Ann, see you on Tuesday."),
];

/// Starts the test, saves [`ANSWERS`] and submits.
async fn answer_and_submit(app: &App) -> Result<Started, db::Error> {
    let started = start(app).await?;
    for (prompt, answer) in ANSWERS {
        save(app, &started, prompt, answer, 1).await?;
    }
    assert_eq!(
        send(app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    Ok(started)
}

/// The student's row of the test's results.
async fn row(app: &App, started: &Started) -> Result<Value, db::Error> {
    let uri = format!("/api/assignments/{}/results", started.test_id);
    let (status, results, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(results[0].clone())
}

/// The marks given in a row of the results, over every skill.
fn total(row: &Value) -> f64 {
    (row["skills"].as_array().into_iter().flatten())
        .filter_map(|skill| skill["awarded"].as_f64())
        .sum()
}

/// Sends `method` to the teacher's `path` under the student's work
/// (`marks/<item>`, `choices/<item>`) with `body`; the status and the work.
async fn change(
    app: &App,
    started: &Started,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/{path}",
        started.test_id, app.student_id
    );
    let (status, work, _) = app.call(method, &uri, Some(&started.teacher), body).await?;
    Ok((status, work))
}

/// Sets `awarded` for the item asking `prompt`; the status and the work.
async fn set_mark(
    app: &App,
    started: &Started,
    prompt: &str,
    awarded: f64,
) -> Result<(StatusCode, Value), db::Error> {
    let path = format!("marks/{}", item_id(started, prompt)?);
    let body = json!({ "awarded": awarded });
    change(app, started, "PUT", &path, Some(body)).await
}

/// Gives the writing the teacher's `marks` of A2 Key's subscales
/// (Content, Organisation, Language); the status and the work of the last.
async fn mark_writing(
    app: &App,
    started: &Started,
    marks: [u8; 3],
) -> Result<(StatusCode, Value), db::Error> {
    let writing = item_id(started, "Write 25 words.")?;
    let mut last = (StatusCode::OK, Value::Null);
    for (name, mark) in ["content", "organisation", "language"]
        .into_iter()
        .zip(marks)
    {
        let path = format!("marks/{writing}/subscales/{name}");
        last = change(app, started, "PUT", &path, Some(json!({ "mark": mark }))).await?;
        if last.0 != StatusCode::OK {
            break;
        }
    }
    Ok(last)
}

/// The mark of the item `id` in `work`.
fn mark_of(work: &Value, id: i64) -> Value {
    (work["marks"].as_array().into_iter().flatten())
        .find(|mark| mark["item_id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

/// The attempt's events of item `id` in order: correct and what they
/// replace.
async fn events_of(
    app: &App,
    started: &Started,
    id: i64,
) -> Result<Vec<(i64, bool, Option<i64>)>, db::Error> {
    Ok(sqlx::query_as(
        "SELECT id, correct, replaces FROM answer_events
         WHERE attempt_id = $1 AND exam_item_id = $2 ORDER BY id",
    )
    .bind(started.attempt)
    .bind(id)
    .fetch_all(app.database.pool())
    .await?)
}

#[tokio::test]
async fn the_table_shows_the_work_waiting_then_marked_by_the_teacher() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let before = row(&app, &started).await?;
    assert_eq!(before["state"], "answering");
    assert_eq!(before["skills"], json!([]));
    for (prompt, answer) in ANSWERS {
        save(&app, &started, prompt, answer, 1).await?;
    }
    assert_eq!(
        send(&app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );

    let waiting = row(&app, &started).await?;
    assert_eq!(waiting["state"], "waiting");
    assert_eq!(waiting["waiting"], 1, "the writing");
    let skills: Vec<&str> = (waiting["skills"].as_array().into_iter().flatten())
        .filter_map(|skill| skill["skill"].as_str())
        .collect();
    assert_eq!(
        skills,
        ["reading", "listening", "writing", "use_of_english"]
    );

    let (status, work) = mark_writing(&app, &started, [2, 1, 1]).await?;
    assert_eq!(status, StatusCode::OK);
    let task = mark_of(&work, item_id(&started, "Write 25 words.")?);
    assert_eq!(task["awarded"], 4.0);
    assert_eq!(task["by_teacher"], true);
    let marked = row(&app, &started).await?;
    assert_eq!(marked["state"], "marked");
    assert!((total(&marked) - total(&waiting) - 4.0).abs() < f64::EPSILON);
    app.stop().await
}

#[tokio::test]
async fn a_mark_by_hand_corrects_the_event_and_the_keys_mark_corrects_it_back()
-> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let gap = item_id(&started, "There is a lot of ___.")?;
    let writing = item_id(&started, "Write 25 words.")?;
    let first = events_of(&app, &started, gap).await?;
    let partial_event = first.first().map(|event| event.0).ok_or("no event")?;
    assert_eq!(first, [(partial_event, false, None)]);

    set_mark(&app, &started, "There is a lot of ___.", 2.0).await?;
    mark_writing(&app, &started, [5, 5, 5]).await?;
    let raised = events_of(&app, &started, gap).await?;
    assert_eq!(
        raised.get(1).map(|event| (event.1, event.2)),
        Some((true, Some(partial_event)))
    );
    let written = events_of(&app, &started, writing).await?;
    assert_eq!(
        written
            .iter()
            .map(|event| (event.1, event.2))
            .collect::<Vec<_>>(),
        [(true, None)]
    );

    // Back to the key's mark: another event says it is partial again.
    let (status, _) = change(&app, &started, "DELETE", &format!("marks/{gap}"), None).await?;
    assert_eq!(status, StatusCode::OK);
    let back = events_of(&app, &started, gap).await?;
    let raised_event = raised.get(1).map(|event| event.0);
    assert_eq!(
        back.get(2).map(|event| (event.1, event.2)),
        Some((false, raised_event))
    );
    app.stop().await
}

#[tokio::test]
async fn a_mark_by_hand_holds_until_the_student_changes_the_answer() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let gap = item_id(&started, "There is a lot of ___.")?;
    let writing = item_id(&started, "Write 25 words.")?;
    set_mark(&app, &started, "There is a lot of ___.", 2.0).await?;
    mark_writing(&app, &started, [5, 5, 5]).await?;

    // The student writes again: the writing's mark goes, the gap's stays.
    reopen(&app, &started).await?;
    let (status, _) = mark_writing(&app, &started, [3, 3, 3]).await?;
    assert_eq!(status, StatusCode::CONFLICT, "the student answers");
    save(
        &app,
        &started,
        "Write 25 words.",
        "Dear Ann, see you soon.",
        2,
    )
    .await?;
    assert_eq!(
        send(&app, &started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    let uri = format!(
        "/api/assignments/{}/students/{}/work",
        started.test_id, app.student_id
    );
    let (_, work, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(work["marked"], true);
    assert_eq!(mark_of(&work, gap)["awarded"], 2.0);
    assert_eq!(mark_of(&work, gap)["by_key"], 1.0);
    assert_eq!(mark_of(&work, writing)["awarded"], Value::Null);
    assert_eq!(events_of(&app, &started, gap).await?.len(), 2, "unchanged");

    app.stop().await
}

#[tokio::test]
async fn changes_that_do_not_apply_are_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let (status, _) = set_mark(&app, &started, "What does the sign say?", 2.0).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "over the maximum");
    let (status, _) = set_mark(&app, &started, "What does the sign say?", -1.0).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "below 0");
    let writing = item_id(&started, "Write 25 words.")?;
    let (status, _) = change(&app, &started, "DELETE", &format!("marks/{writing}"), None).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "no key's mark");
    let sign = item_id(&started, "What does the sign say?")?;
    let (status, _) = change(&app, &started, "PUT", &format!("choices/{sign}"), None).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "not a choose-one task"
    );
    let (status, work) = change(&app, &started, "PUT", &format!("choices/{writing}"), None).await?;
    assert_eq!(status, StatusCode::OK, "the written task of its group");
    assert_eq!(mark_of(&work, writing)["choice"], "counts");
    let body = Some(json!({ "awarded": 1 }));
    let (status, _) = change(&app, &started, "PUT", "marks/999999", body).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let uri = format!("/api/assignments/{}/students/999999/work", started.test_id);
    let (status, _, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = app.call("GET", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn writing_changes_that_do_not_apply_are_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let writing = item_id(&started, "Write 25 words.")?;
    let sign = item_id(&started, "What does the sign say?")?;
    let (status, _) = set_mark(&app, &started, "Write 25 words.", 4.0).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "writing is marked by subscales"
    );
    let subscale = |name: &str| format!("marks/{writing}/subscales/{name}");
    let over = Some(json!({ "mark": 6 }));
    let (status, _) = change(&app, &started, "PUT", &subscale("content"), over).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "over the subscale's top"
    );
    let mark = Some(json!({ "mark": 2 }));
    let (status, _) = change(&app, &started, "PUT", &subscale("style"), mark).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "no such subscale");
    let (status, _) = change(
        &app,
        &started,
        "PUT",
        &format!("marks/{sign}/subscales/content"),
        Some(json!({ "mark": 1 })),
    )
    .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "not writing");
    let (status, _) = change(&app, &started, "POST", &format!("marks/{writing}/ai"), None).await?;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the AI's job did not fail"
    );
    app.stop().await
}

#[tokio::test]
async fn the_work_has_the_papers_with_keys_and_the_answers() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let uri = format!(
        "/api/assignments/{}/students/{}/work",
        started.test_id, app.student_id
    );
    let (status, work, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(work["marks"].as_array().map(Vec::len), Some(12));
    let sign = item_id(&started, "What does the sign say?")?;
    let answer = (work["answers"].as_array().into_iter().flatten())
        .find(|answer| answer["item_id"] == sign)
        .map(|answer| answer["answer"].clone());
    assert_eq!(answer, Some(json!("B")));
    let gap = mark_of(&work, item_id(&started, "There is a lot of ___.")?);
    assert_eq!(gap["note"], json!({ "code": "partial" }));
    let keyed = (work["sections"].as_array().into_iter().flatten())
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .any(|item| item["item"]["correct"].is_string());
    assert!(keyed, "the teacher's sections carry their keys");
    app.stop().await
}

/// The `field` of every entry of the array `list`.
fn each_of(list: &Value, field: &str) -> Vec<Value> {
    (list.as_array().into_iter().flatten())
        .map(|entry| entry[field].clone())
        .collect()
}

#[tokio::test]
async fn the_work_has_its_marks_by_skill_and_the_cambridge_scale() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let (status, work) = change(&app, &started, "GET", "work", None).await?;
    assert_eq!(status, StatusCode::OK);
    let skills = json!(["reading", "listening", "writing", "use_of_english"]);
    assert_eq!(
        each_of(&work["skills"], "skill"),
        skills.as_array().cloned().unwrap_or_default()
    );
    // A2 Key reports no Use of English. Reading 2 of 5 is 12 of 30: 97, no
    // CEFR level below 100; listening 0 of 4 (the blank colouring gets 0)
    // is below 82; the writing waits.
    let scale = &work["scale"];
    assert_eq!(
        (scale["lowest"].clone(), scale["highest"].clone()),
        (json!(82), json!(150))
    );
    let standings = [
        json!({ "kind": "scored", "score": 97, "cefr": null }),
        json!({ "kind": "below" }),
        json!({ "kind": "waiting" }),
    ];
    assert_eq!(each_of(&scale["skills"], "standing"), standings);
    assert_eq!(scale["overall"], json!({ "kind": "waiting" }));

    // Every item at full marks: every skill and the whole at the top, 150.
    let writing = item_id(&started, "Write 25 words.")?;
    let marks: Vec<(Value, Value)> = (work["marks"].as_array().into_iter().flatten())
        .filter(|mark| mark["item_id"] != writing)
        .map(|mark| (mark["item_id"].clone(), mark["max"].clone()))
        .collect();
    let mut last = mark_writing(&app, &started, [5, 5, 5]).await?.1;
    for (item, max) in marks {
        let body = json!({ "awarded": max });
        let (status, work) =
            change(&app, &started, "PUT", &format!("marks/{item}"), Some(body)).await?;
        assert_eq!(status, StatusCode::OK);
        last = work;
    }
    let top = json!({ "kind": "scored", "score": 150, "cefr": "B1" });
    assert_eq!(
        each_of(&last["scale"]["skills"], "standing"),
        vec![top.clone(); 3]
    );
    assert_eq!(last["scale"]["overall"], top);
    app.stop().await
}

#[tokio::test]
async fn the_csv_has_a_row_per_student_safe_for_a_spreadsheet() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = answer_and_submit(&app).await?;
    let request = Request::builder()
        .uri(format!("/api/assignments/{}/results.csv", started.test_id))
        .header(header::COOKIE, &started.teacher)
        .body(Body::empty())?;
    let response = app.send(request).await?;
    assert_eq!(response.status(), StatusCode::OK);
    let kind = response.headers().get(header::CONTENT_TYPE).cloned();
    assert_eq!(
        kind.as_ref().and_then(|kind| kind.to_str().ok()),
        Some("text/csv; charset=utf-8")
    );
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    let text = String::from_utf8(bytes.to_vec())?;
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    assert!(
        lines
            .next()
            .is_some_and(|header| header.starts_with("\"student\",\"state\""))
    );
    assert!(
        lines
            .next()
            .is_some_and(|line| line.starts_with("\"student\",\"waiting\""))
    );
    assert_eq!(lines.next(), None);
    app.stop().await
}
