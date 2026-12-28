//! Integration tests of integrity (step 3.4): the runner page's events
//! kept once each, append-only, for the student's own attempt only, listed
//! for the teacher in the page's order with the flags they give, and a
//! flagged attempt that keeps its marks. What an event of each kind may
//! carry is unit-tested in `src/integrity/events_tests.rs`, the rules in
//! `src/integrity/rules_tests.rs`.

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{at, create, join, open_test};
use attempt_fixture::{Started, item_id, save, send, start};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::db;

/// The id of the first item of the attempt's exam.
fn first_item(started: &Started) -> Result<i64, db::Error> {
    started.view["sections"][0]["items"][0]["id"]
        .as_i64()
        .ok_or_else(|| "no item".into())
}

/// Posts `batch` to attempt `attempt` as `cookie`; the status.
async fn post(
    app: &App,
    cookie: &str,
    attempt: i64,
    batch: &Value,
) -> Result<StatusCode, db::Error> {
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/my/attempts/{attempt}/events"))
        .header(header::COOKIE, cookie)
        .header(header::USER_AGENT, "Mozilla/5.0 (test runner)")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(batch.to_string()))?;
    Ok(app.send(request).await?.status())
}

/// What the teacher reads of the student's behaviour; the status, the
/// flags and the events.
async fn behaviour(app: &App, started: &Started) -> Result<(StatusCode, Value, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/behaviour",
        started.test_id, app.student_id
    );
    let (status, body, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    Ok((status, body["flags"].clone(), body["events"].clone()))
}

/// The events the teacher reads for the student; the status and the list.
async fn events(app: &App, started: &Started) -> Result<(StatusCode, Value), db::Error> {
    let (status, _, list) = behaviour(app, started).await?;
    Ok((status, list))
}

/// A page load, a leave and a return, and an answer on page `page`.
fn a_page(page: &str, item: i64) -> Value {
    json!({
        "page": page,
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "hidden", "page_ms": 5000 },
            { "seq": 2, "kind": "visible", "page_ms": 9000 },
            { "seq": 3, "kind": "answer", "page_ms": 9800, "item_id": item },
        ],
    })
}

/// The `field` of every event in `list`.
fn column(list: &Value, field: &str) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|event| event[field].clone())
        .collect()
}

#[tokio::test]
async fn events_sent_twice_are_kept_once_in_the_page_order() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let (_, none) = events(&app, &started).await?;
    assert_eq!(none, json!([]));
    let first = a_page("page-first", first_item(&started)?);
    assert_eq!(
        post(&app, &started.student, started.attempt, &first).await?,
        StatusCode::NO_CONTENT
    );
    // A retry of the same batch, and the next page with its own numbers.
    assert_eq!(
        post(&app, &started.student, started.attempt, &first).await?,
        StatusCode::NO_CONTENT
    );
    let second = a_page("page-second", first_item(&started)?);
    assert_eq!(
        post(&app, &started.student, started.attempt, &second).await?,
        StatusCode::NO_CONTENT
    );
    let (status, list) = events(&app, &started).await?;
    assert_eq!(status, StatusCode::OK);
    let kinds = ["page_load", "hidden", "visible", "answer"].map(Value::from);
    assert_eq!(column(&list, "kind"), [kinds.clone(), kinds].concat());
    let pages = column(&list, "page");
    assert_eq!(pages[0], "page-first");
    assert_eq!(pages[4], "page-second");
    let agents = column(&list, "user_agent");
    assert_eq!(agents[0], "Mozilla/5.0 (test runner)");
    assert_eq!(
        agents[1],
        Value::Null,
        "the User-Agent goes with page loads only"
    );
    assert_eq!(list[3]["item_id"], first_item(&started)?);
    app.stop().await
}

#[tokio::test]
async fn only_the_student_of_the_attempt_sends_events_of_its_exam() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let batch = a_page("page-first", first_item(&started)?);
    let other = app.login("other").await?;
    assert_eq!(
        post(&app, &other, started.attempt, &batch).await?,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        post(&app, &started.teacher, started.attempt, &batch).await?,
        StatusCode::FORBIDDEN
    );
    let foreign = a_page("page-first", first_item(&started)? + 100_000);
    assert_eq!(
        post(&app, &started.student, started.attempt, &foreign).await?,
        StatusCode::NOT_FOUND
    );
    let broken =
        json!({ "page": "page-first", "events": [{ "seq": 0, "kind": "answer", "page_ms": 5 }] });
    assert_eq!(
        post(&app, &started.student, started.attempt, &broken).await?,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, list) = events(&app, &started).await?;
    assert_eq!(list, json!([]));
    // Another student's view of the teacher's route.
    let uri = format!(
        "/api/assignments/{}/students/{}/behaviour",
        started.test_id, app.student_id
    );
    let (status, _, _) = app.call("GET", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn events_come_after_a_submit_and_stay_unchanged() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let uri = format!("/api/my/attempts/{}/submit", started.attempt);
    let (status, _, _) = app.call("POST", &uri, Some(&started.student), None).await?;
    assert_eq!(status, StatusCode::OK);
    // What the page could not send before the hand-in comes after it.
    let batch = a_page("page-first", first_item(&started)?);
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let pool = app.database.pool();
    let update = sqlx::query("UPDATE integrity_events SET page_ms = 0")
        .execute(pool)
        .await;
    assert!(update.is_err(), "an event is never changed");
    let delete = sqlx::query("DELETE FROM integrity_events")
        .execute(pool)
        .await;
    assert!(delete.is_err(), "an event is never removed");
    let (_, list) = events(&app, &started).await?;
    assert_eq!(column(&list, "page_ms").len(), 4);
    app.stop().await
}

#[tokio::test]
async fn an_attempt_full_of_events_takes_no_more() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    sqlx::query(
        "INSERT INTO integrity_events (attempt_id, page, seq, kind, page_ms, received_at)
         SELECT $1, 'page-filled', n, 'blur', n, now() FROM generate_series(0, 19998) AS n",
    )
    .bind(started.attempt)
    .execute(app.database.pool())
    .await?;
    let batch = a_page("page-first", first_item(&started)?);
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    app.stop().await
}

/// Answers right, partly right and a writing that waits for the teacher.
const ANSWERS: [(&str, &str); 3] = [
    ("What does the sign say?", "B"),
    ("There is a lot of ___.", "competing"),
    (
        "Write 25 words.",
        "Dear Ann, see you on Tuesday and bring the map, please.",
    ),
];

/// Saves [`ANSWERS`] in `started`.
async fn answer(app: &App, started: &Started) -> Result<(), db::Error> {
    for (prompt, answer) in ANSWERS {
        save(app, started, prompt, answer, 1).await?;
    }
    Ok(())
}

/// A second test of the exam of `first`, started by the student.
async fn start_again(app: &App, first: &Started) -> Result<Started, db::Error> {
    let exam_id: i64 = sqlx::query_scalar("SELECT exam_id FROM assignments WHERE id = $1")
        .bind(first.test_id)
        .fetch_one(app.database.pool())
        .await?;
    let mut body = open_test(app, exam_id, &[app.student_id]).await?;
    body["closes_at"] = json!(at(app, "3 hours").await?);
    let test_id = create(app, &first.teacher, body).await?;
    let (status, attempt) = join(app, &first.student, test_id).await?;
    assert_eq!(status, StatusCode::CREATED);
    let attempt = attempt.as_i64().ok_or("no attempt id")?;
    let uri = format!("/api/my/attempts/{attempt}");
    let (_, view, _) = app.call("GET", &uri, Some(&first.student), None).await?;
    Ok(Started {
        teacher: first.teacher.clone(),
        student: first.student.clone(),
        test_id,
        attempt,
        view,
    })
}

/// Hands in, then the student's row of the test's results.
async fn submitted_row(app: &App, started: &Started) -> Result<Value, db::Error> {
    assert_eq!(
        send(app, started, "POST", "submit", None).await?,
        StatusCode::OK
    );
    let uri = format!("/api/assignments/{}/results", started.test_id);
    let (status, results, _) = app.call("GET", &uri, Some(&started.teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(results[0].clone())
}

#[tokio::test]
async fn a_flagged_attempt_keeps_its_marks() -> Result<(), db::Error> {
    let app = App::start().await?;
    let flagged = start(&app).await?;
    answer(&app, &flagged).await?;
    // The whole writing came in at once, from a script.
    let writing = item_id(&flagged, "Write 25 words.")?;
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "insert", "page_ms": 9000, "item_id": writing, "chars": 55,
              "input_type": "insertText", "scripted": true },
        ],
    });
    assert_eq!(
        post(&app, &flagged.student, flagged.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let flagged_row = submitted_row(&app, &flagged).await?;
    let (status, flags, _) = behaviour(&app, &flagged).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(flags[0]["severity"], "strong");
    assert_eq!(flags[0]["finding"]["rule"], "text_appeared_without_typing");
    assert_eq!(flags[0]["finding"]["answer_chars"], 55);
    assert_eq!(
        flags[0]["events"],
        json!([{ "page": "page-first", "seq": 1 }])
    );
    assert_eq!(flagged_row["flag"], "strong");
    // The same answers at another test, with nothing recorded.
    let clean = start_again(&app, &flagged).await?;
    answer(&app, &clean).await?;
    let clean_row = submitted_row(&app, &clean).await?;
    assert_eq!(clean_row["flag"], Value::Null);
    assert_eq!(flagged_row["skills"], clean_row["skills"]);
    assert_ne!(flagged_row["skills"], json!([]), "marked");
    app.stop().await
}

/// The id of the first part of the attempt's exam.
fn first_section(started: &Started) -> Result<i64, db::Error> {
    started.view["sections"][0]["id"]
        .as_i64()
        .ok_or_else(|| "no section".into())
}

#[tokio::test]
async fn moves_opens_paragraphs_and_the_device_are_kept_with_their_fields() -> Result<(), db::Error>
{
    let app = App::start().await?;
    let started = start(&app).await?;
    let (section, item) = (first_section(&started)?, first_item(&started)?);
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "device_info", "page_ms": 41, "device": "device-0001",
              "model": "Pixel 7", "screen_w": 412, "screen_h": 915, "dpr_pct": 263 },
            { "seq": 2, "kind": "part", "page_ms": 50, "section_id": section },
            { "seq": 3, "kind": "open", "page_ms": 900, "item_id": item },
            { "seq": 4, "kind": "para", "page_ms": 3000, "section_id": section,
              "para_from": 2, "para_to": 4 },
            { "seq": 5, "kind": "part", "page_ms": 5000 },
        ],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let (_, list) = events(&app, &started).await?;
    let kinds = ["page_load", "device_info", "part", "open", "para", "part"].map(Value::from);
    assert_eq!(column(&list, "kind"), kinds);
    assert_eq!(list[1]["model"], "Pixel 7");
    assert_eq!(
        [
            &list[1]["screen_w"],
            &list[1]["screen_h"],
            &list[1]["dpr_pct"]
        ],
        [&json!(412), &json!(915), &json!(263)]
    );
    assert_eq!(list[1]["user_agent"], Value::Null);
    assert_eq!(list[2]["section_id"], section);
    assert_eq!(list[3]["item_id"], item);
    assert_eq!(
        [
            &list[4]["section_id"],
            &list[4]["para_from"],
            &list[4]["para_to"]
        ],
        [&json!(section), &json!(2), &json!(4)]
    );
    assert_eq!(list[5]["section_id"], Value::Null, "the review screen");
    refuses_another_exams_part(&app, &started, section + 100_000).await?;
    app.stop().await
}

/// Checks that a move to part `foreign`, or its paragraphs on screen, is
/// refused with a 404: the part is not of the attempt's exam.
async fn refuses_another_exams_part(
    app: &App,
    started: &Started,
    foreign: i64,
) -> Result<(), db::Error> {
    for kind in ["part", "para"] {
        let mut event = json!({ "seq": 6, "kind": kind, "page_ms": 6000, "section_id": foreign });
        if kind == "para" {
            event["para_from"] = json!(0);
            event["para_to"] = json!(0);
        }
        let batch = json!({ "page": "page-first", "events": [event] });
        assert_eq!(
            post(app, &started.student, started.attempt, &batch).await?,
            StatusCode::NOT_FOUND,
            "{kind}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn moves_past_their_budget_are_skipped_and_leaves_still_kept() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    sqlx::query(
        "INSERT INTO integrity_events (attempt_id, page, seq, kind, page_ms, received_at)
         SELECT $1, 'page-filled', n, 'part', n, now() FROM generate_series(0, 7999) AS n",
    )
    .bind(started.attempt)
    .execute(app.database.pool())
    .await?;
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "part", "page_ms": 10 },
            { "seq": 1, "kind": "hidden", "page_ms": 5000 },
            { "seq": 2, "kind": "open", "page_ms": 6000, "item_id": first_item(&started)? },
            { "seq": 3, "kind": "visible", "page_ms": 9000 },
            { "seq": 4, "kind": "para", "page_ms": 9500, "section_id": first_section(&started)?,
              "para_from": 0, "para_to": 1 },
        ],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let kept: Vec<String> = sqlx::query_scalar(
        "SELECT kind FROM integrity_events WHERE attempt_id = $1 AND page = 'page-first'
         ORDER BY seq",
    )
    .bind(started.attempt)
    .fetch_all(app.database.pool())
    .await?;
    assert_eq!(kept, ["hidden", "visible"]);
    app.stop().await
}

/// Checks that a text of 4001 code points, or a text on an allowed paste,
/// is refused with a `422` and nothing of its batch is kept.
async fn refuses_a_longer_text_or_another_kind(
    app: &App,
    started: &Started,
) -> Result<(), db::Error> {
    for (kind, text) in [
        ("paste_blocked", "a".repeat(4001)),
        ("paste", "B".to_owned()),
    ] {
        let over = json!({ "page": "page-first", "events": [
            { "seq": 4, "kind": kind, "page_ms": 8000, "chars": 4001, "refused_text": text },
        ] });
        assert_eq!(
            post(app, &started.student, started.attempt, &over).await?,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{kind}"
        );
    }
    let (_, list) = events(app, started).await?;
    assert_eq!(
        column(&list, "kind").len(),
        4,
        "nothing of a refused batch kept"
    );
    Ok(())
}

#[tokio::test]
async fn a_refused_paste_keeps_its_text_up_to_four_thousand_code_points() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let item = first_item(&started)?;
    // A long text cut by the page: its first 4000 code points, the whole
    // length in `chars`.
    let cut = "я".repeat(4000);
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "paste_blocked", "page_ms": 5000, "item_id": item,
              "chars": 26, "refused_text": "Dear Ann,\nsee you on Tuesday" },
            { "seq": 2, "kind": "paste_blocked", "page_ms": 6000, "item_id": item,
              "chars": 5200, "refused_text": cut },
            { "seq": 3, "kind": "paste_blocked", "page_ms": 7000, "chars": 12 },
        ],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let (_, list) = events(&app, &started).await?;
    let texts = column(&list, "refused_text");
    assert_eq!(texts[0], Value::Null, "only a refused paste has a text");
    assert_eq!(texts[1], "Dear Ann,\nsee you on Tuesday");
    assert_eq!(texts[2], json!(cut));
    assert_eq!(list[2]["chars"], 5200);
    assert_eq!(texts[3], Value::Null, "a page before the change sends none");
    refuses_a_longer_text_or_another_kind(&app, &started).await?;
    let stored = sqlx::query(
        "INSERT INTO integrity_events (attempt_id, page, seq, kind, page_ms, chars, refused_text,
                                       received_at)
         VALUES ($1, 'page-direct', 0, 'paste_blocked', 0, 4001, repeat('a', 4001), now())",
    )
    .bind(started.attempt)
    .execute(app.database.pool())
    .await;
    assert!(stored.is_err(), "the database refuses a longer text too");
    app.stop().await
}

#[tokio::test]
async fn input_stats_are_kept_in_order_and_impossible_ones_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let item = first_item(&started)?;
    let stats = json!({ "typed": 300, "words": 2, "word_chars": 18, "phrases": 1,
                        "phrase_chars": 40, "replaced": 1, "replaced_chars": 4 });
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "input_stats", "page_ms": 9000, "item_id": item,
              "input_stats": stats },
            { "seq": 2, "kind": "paste_blocked", "page_ms": 9500, "item_id": item, "chars": 36,
              "refused_text": "A ready sentence from the clipboard.",
              "input_type": "insertText", "scripted": false },
        ],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let (_, list) = events(&app, &started).await?;
    assert_eq!(list[1]["input_stats"], stats, "read back by name");
    assert_eq!(list[0]["input_stats"], Value::Null);
    assert_eq!(list[2]["input_type"], "insertText");
    let stored: Vec<i32> = sqlx::query_scalar(
        "SELECT unnest(input_stats) FROM integrity_events
         WHERE attempt_id = $1 AND kind = 'input_stats'",
    )
    .bind(started.attempt)
    .fetch_all(app.database.pool())
    .await?;
    assert_eq!(
        stored,
        [300, 2, 18, 1, 40, 1, 4],
        "one array in the server's order"
    );
    refuses_impossible_counts(&app, &started, item).await?;
    app.stop().await
}

/// Checks that impossible counts are refused with a `422`, and counts on
/// another kind by the database.
async fn refuses_impossible_counts(
    app: &App,
    started: &Started,
    item: i64,
) -> Result<(), db::Error> {
    // Two words cannot add 30 characters.
    let wrong = json!({ "page": "page-first", "events": [
        { "seq": 3, "kind": "input_stats", "page_ms": 9900, "item_id": item,
          "input_stats": { "typed": 0, "words": 2, "word_chars": 30, "phrases": 0,
                           "phrase_chars": 0, "replaced": 0, "replaced_chars": 0 } },
    ] });
    assert_eq!(
        post(app, &started.student, started.attempt, &wrong).await?,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let direct = sqlx::query(
        "INSERT INTO integrity_events (attempt_id, page, seq, kind, page_ms, input_stats,
                                       received_at)
         VALUES ($1, 'page-direct', 0, 'answer', 0, '{1,0,0,0,0,0,0}', now())",
    )
    .bind(started.attempt)
    .execute(app.database.pool())
    .await;
    assert!(
        direct.is_err(),
        "the database keeps counts only on input_stats"
    );
    Ok(())
}

#[tokio::test]
async fn a_translation_and_its_end_are_kept_with_the_language_and_signs() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app).await?;
    let item = first_item(&started)?;
    let batch = json!({
        "page": "page-first",
        "events": [
            { "seq": 0, "kind": "page_load", "page_ms": 40, "device": "device-0001" },
            { "seq": 1, "kind": "translated", "page_ms": 2000, "translated_to": "ru",
              "detected_by": "class,lang" },
            { "seq": 2, "kind": "answer", "page_ms": 4000, "item_id": item },
            { "seq": 3, "kind": "untranslated", "page_ms": 9000 },
            { "seq": 4, "kind": "translated", "page_ms": 12000, "detected_by": "sentinel" },
        ],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &batch).await?,
        StatusCode::NO_CONTENT
    );
    let (_, list) = events(&app, &started).await?;
    let kinds = [
        "page_load",
        "translated",
        "answer",
        "untranslated",
        "translated",
    ];
    assert_eq!(column(&list, "kind"), kinds.map(Value::from));
    assert_eq!(
        [&list[1]["translated_to"], &list[1]["detected_by"]],
        [&json!("ru"), &json!("class,lang")]
    );
    assert_eq!(list[3]["detected_by"], Value::Null);
    assert_eq!(
        list[4]["translated_to"],
        Value::Null,
        "the language unknown"
    );
    let unknown_sign = json!({
        "page": "page-second",
        "events": [{ "seq": 0, "kind": "translated", "page_ms": 10, "detected_by": "camera" }],
    });
    assert_eq!(
        post(&app, &started.student, started.attempt, &unknown_sign).await?,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    app.stop().await
}
