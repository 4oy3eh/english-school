//! Integration tests of an attempt (steps 3.2a and 3.2c): the exam a
//! student gets without keys, saving answers, the part on screen,
//! submitting, the time the teacher gives, and the listening tracks. The
//! rules of the time and of the tracks are unit-tested in
//! `src/attempts/time_tests.rs` and `listening_tests.rs`; these tests
//! check that the routes keep them at the database's clock.

mod assignment_fixture;
mod common;
mod exam_fixture;

use assignment_fixture::{at, create, join, open_test, published_exam};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::db;

/// A started test: the teacher's and the student's cookies, the exam,
/// the test and the attempt ids.
struct Started {
    teacher: String,
    student: String,
    exam_id: i64,
    test_id: i64,
    attempt: i64,
}

/// The made-up exam given in the open test (both papers, 60 + 35 minutes,
/// closing in 3 hours) as `change` alters it, started by `student`.
async fn start(app: &App, change: impl FnOnce(&mut Value)) -> Result<Started, db::Error> {
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(app, &teacher).await?;
    let mut body = open_test(app, exam_id, &[app.student_id]).await?;
    // Closing in 3 hours, the close time cuts none of the test's minutes.
    body["closes_at"] = json!(at(app, "3 hours").await?);
    change(&mut body);
    let test_id = create(app, &teacher, body).await?;
    let student = app.login("student").await?;
    let (status, attempt) = join(app, &student, test_id).await?;
    assert_eq!(status, StatusCode::CREATED);
    Ok(Started {
        teacher,
        student,
        exam_id,
        test_id,
        attempt: attempt.as_i64().ok_or("no attempt id")?,
    })
}

/// The attempt as `cookie` reads it.
async fn read(app: &App, cookie: &str, attempt: i64) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/attempts/{attempt}");
    let (status, body, _) = app.call("GET", &uri, Some(cookie), None).await?;
    Ok((status, body))
}

/// The id of the item asking `prompt` in an attempt's sections.
fn item_id(view: &Value, prompt: &str) -> Result<i64, db::Error> {
    let sections = view["sections"].as_array().ok_or("no sections")?;
    sections
        .iter()
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .find(|item| item["item"]["prompt"] == prompt)
        .and_then(|item| item["id"].as_i64())
        .ok_or_else(|| format!("no item {prompt}").into())
}

/// Saves `answer` with `revision` to `item`; the status and the time.
async fn save(
    app: &App,
    started: &Started,
    item: i64,
    answer: &str,
    revision: i32,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/attempts/{}/answers/{item}", started.attempt);
    let body = json!({ "answer": answer, "revision": revision });
    let (status, time, _) = app
        .call("PUT", &uri, Some(&started.student), Some(body))
        .await?;
    Ok((status, time))
}

/// Posts `action` (`submit`, `resume`) to the attempt; the status and time.
async fn act(app: &App, started: &Started, action: &str) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/attempts/{}/{action}", started.attempt);
    let (status, time, _) = app.call("POST", &uri, Some(&started.student), None).await?;
    Ok((status, time))
}

/// The teacher gives `minutes` to the student; the status and the time.
async fn give(
    app: &App,
    started: &Started,
    minutes: u16,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!(
        "/api/assignments/{}/students/{}/time",
        started.test_id, app.student_id
    );
    let body = json!({ "minutes": minutes });
    let (status, time, _) = app
        .call("POST", &uri, Some(&started.teacher), Some(body))
        .await?;
    Ok((status, time))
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

/// Whether `time` runs with between `minutes - 1` and `minutes` left.
fn runs_with(time: &Value, minutes: i64) -> bool {
    let left = time["remaining_ms"].as_i64().unwrap_or(-1);
    time["state"] == "running" && left > (minutes - 1) * 60_000 && left <= minutes * 60_000
}

/// The standing of the only test in the student's "My tests".
async fn standing(app: &App, started: &Started) -> Result<Value, db::Error> {
    let (_, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&started.student), None)
        .await?;
    Ok(mine[0]["standing"].clone())
}

/// Names of fields that hold an answer key, a rubric or marks.
const KEY_FIELDS: [&str; 10] = [
    "correct",
    "accepted",
    "accepted_variants",
    "partial",
    "partial_points",
    "answers",
    "rubric",
    "key",
    "target",
    "points",
];

#[tokio::test]
async fn a_student_gets_the_test_papers_without_keys() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |body| body["papers"] = json!(["listening"])).await?;
    let (status, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(view["title"], "A2 Key for group 1");
    assert_eq!(view["exam_id"], started.exam_id);
    assert!(runs_with(&view["time"], 35), "{}", view["time"]);
    let sections = view["sections"].as_array().ok_or("no sections")?;
    assert_ne!(sections.len(), 0);
    assert!(
        sections
            .iter()
            .all(|section| section["paper"] == "listening")
    );
    for item in sections
        .iter()
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
    {
        let fields = item["item"].as_object().ok_or("an item is not an object")?;
        for key in KEY_FIELDS {
            assert!(!fields.contains_key(key), "{key} in {item}");
        }
    }

    let (other_status, _) = read(&app, &app.login("other").await?, started.attempt).await?;
    assert_eq!(other_status, StatusCode::NOT_FOUND);
    let (teacher_status, _) = read(&app, &started.teacher, started.attempt).await?;
    assert_eq!(teacher_status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn answers_are_saved_and_a_late_retry_does_not_replace_a_newer_one() -> Result<(), db::Error>
{
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    let item = item_id(&view, "What does the sign say?")?;

    let (status, time) = save(&app, &started, item, "A", 2).await?;
    assert_eq!(status, StatusCode::OK);
    assert!(runs_with(&time, 95), "{time}");
    assert_eq!(save(&app, &started, item, "B", 1).await?.0, StatusCode::OK);
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(
        view["answers"],
        json!([{ "item_id": item, "answer": "A", "revision": 2 }])
    );
    assert_eq!(save(&app, &started, item, "B", 3).await?.0, StatusCode::OK);
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(view["answers"][0]["answer"], "B");

    let too_large = "x".repeat(256 * 1024 + 1);
    let cases = [
        (item, "C", 0, StatusCode::UNPROCESSABLE_ENTITY),
        (item, too_large.as_str(), 4, StatusCode::PAYLOAD_TOO_LARGE),
        (item + 10_000, "C", 4, StatusCode::NOT_FOUND),
    ];
    for (target, answer, revision, expected) in cases {
        let (status, _) = save(&app, &started, target, answer, revision).await?;
        assert_eq!(status, expected, "revision {revision}, item {target}");
    }
    app.stop().await
}

#[tokio::test]
async fn an_item_of_a_paper_not_sat_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |body| body["papers"] = json!(["listening"])).await?;
    let reading_item: i64 = sqlx::query_scalar(
        "SELECT i.id FROM exam_items i JOIN exam_sections s ON s.id = i.section_id
         WHERE s.skill = 'reading' LIMIT 1",
    )
    .fetch_one(app.database.pool())
    .await?;
    let (status, _) = save(&app, &started, reading_item, "A", 1).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn the_part_on_screen_is_kept_for_a_reload() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(view["section_id"], Value::Null);
    let second = view["sections"][1]["id"].clone();
    let uri = format!("/api/my/attempts/{}/section", started.attempt);
    for _ in 0..2 {
        let body = json!({ "section_id": second });
        let (status, _, _) = app
            .call("PUT", &uri, Some(&started.student), Some(body))
            .await?;
        assert_eq!(status, StatusCode::OK);
    }
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(view["section_id"], second);
    let seen: i64 =
        sqlx::query_scalar("SELECT count(*) FROM attempt_sections_seen WHERE attempt_id = $1")
            .bind(started.attempt)
            .fetch_one(app.database.pool())
            .await?;
    assert_eq!(seen, 1, "a part is first seen once");
    app.stop().await
}

#[tokio::test]
async fn a_submitted_attempt_takes_answers_again_only_after_given_time_and_start()
-> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    let item = item_id(&view, "What does the sign say?")?;

    let (status, time) = act(&app, &started, "submit").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(time, json!({ "state": "finished", "ending": "submitted" }));
    assert_eq!(standing(&app, &started).await?, "finished");
    assert_eq!(
        save(&app, &started, item, "A", 1).await?.0,
        StatusCode::CONFLICT
    );
    assert_eq!(act(&app, &started, "submit").await?.0, StatusCode::CONFLICT);
    assert_eq!(act(&app, &started, "resume").await?.0, StatusCode::CONFLICT);

    let (status, time) = give(&app, &started, 10).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(time, json!({ "state": "waiting", "minutes": 10 }));
    assert_eq!(standing(&app, &started).await?, "waiting");
    assert_eq!(
        save(&app, &started, item, "A", 1).await?.0,
        StatusCode::CONFLICT
    );

    let (status, time) = act(&app, &started, "resume").await?;
    assert_eq!(status, StatusCode::OK);
    assert!(runs_with(&time, 10), "only the minutes given run: {time}");
    assert_eq!(save(&app, &started, item, "A", 1).await?.0, StatusCode::OK);
    assert_eq!(standing(&app, &started).await?, "running");
    app.stop().await
}

#[tokio::test]
async fn time_given_during_a_run_moves_its_end_and_the_test_minutes_stay() -> Result<(), db::Error>
{
    let app = App::start().await?;
    let started = start(&app, |body| {
        body["students"] = json!([{ "student_id": app.student_id, "extra_minutes": 5 }]);
    })
    .await?;
    let (status, time) = give(&app, &started, 15).await?;
    assert_eq!(status, StatusCode::OK);
    assert!(runs_with(&time, 95 + 5 + 15), "{time}");

    // The teacher shortens the test: the student who started keeps theirs.
    let mut changed = open_test(&app, started.exam_id, &[app.student_id]).await?;
    changed["minutes"] = json!(30);
    changed["closes_at"] = json!(at(&app, "3 hours").await?);
    changed["students"] = json!([{ "student_id": app.student_id, "extra_minutes": 5 }]);
    let uri = format!("/api/assignments/{}", started.test_id);
    let (status, _, _) = app
        .call("PUT", &uri, Some(&started.teacher), Some(changed))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert!(runs_with(&view["time"], 115), "{}", view["time"]);
    let (_, listed, _) = app
        .call("GET", "/api/assignments", Some(&started.teacher), None)
        .await?;
    assert!(runs_with(&listed[0]["students"][0]["attempt"], 115));
    app.stop().await
}

#[tokio::test]
async fn an_attempt_past_its_time_and_the_close_waits_for_given_minutes() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    let item = item_id(&view, "What does the sign say?")?;
    age(&app, &started, "3 hours").await?;

    let (_, view) = read(&app, &started.student, started.attempt).await?;
    assert_eq!(
        view["time"],
        json!({ "state": "finished", "ending": "time_up" })
    );
    assert_eq!(
        save(&app, &started, item, "A", 1).await?.0,
        StatusCode::CONFLICT
    );

    // The test closes; minutes given now still run in full.
    sqlx::query("UPDATE assignments SET opens_at = now() - interval '4 hours', closes_at = now() - interval '1 minute' WHERE id = $1")
        .bind(started.test_id)
        .execute(app.database.pool())
        .await?;
    let (_, mine, _) = app
        .call("GET", "/api/my/assignments", Some(&started.student), None)
        .await?;
    assert_eq!(
        mine,
        json!([]),
        "a closed test whose time is over is not listed"
    );
    give(&app, &started, 20).await?;
    assert_eq!(standing(&app, &started).await?, "waiting");
    let (status, time) = act(&app, &started, "resume").await?;
    assert_eq!(status, StatusCode::OK);
    assert!(runs_with(&time, 20), "{time}");
    assert_eq!(save(&app, &started, item, "A", 1).await?.0, StatusCode::OK);
    app.stop().await
}

#[tokio::test]
async fn only_a_teacher_gives_time_to_a_student_who_started() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let test_id = create(
        &app,
        &teacher,
        open_test(&app, exam_id, &[app.student_id]).await?,
    )
    .await?;
    let uri = format!(
        "/api/assignments/{test_id}/students/{}/time",
        app.student_id
    );
    let (status, _, _) = app
        .call("POST", &uri, Some(&teacher), Some(json!({ "minutes": 5 })))
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND, "not started");

    let student = app.login("student").await?;
    join(&app, &student, test_id).await?;
    for minutes in [0, 601] {
        let body = json!({ "minutes": minutes });
        let (status, _, _) = app.call("POST", &uri, Some(&teacher), Some(body)).await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{minutes}");
    }
    let body = json!({ "minutes": 5 });
    let (status, _, _) = app.call("POST", &uri, Some(&student), Some(body)).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn a_student_sitting_a_test_gets_its_files_and_another_does_not() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let other = app.login("other").await?;
    let uri = format!("/api/exams/{}/assets/sign.png", started.exam_id);
    for (cookie, expected) in [
        (&started.student, StatusCode::OK),
        (&other, StatusCode::FORBIDDEN),
    ] {
        let request = Request::get(&uri)
            .header(header::COOKIE, cookie.as_str())
            .body(Body::empty())?;
        assert_eq!(app.send(request).await?.status(), expected);
    }
    app.stop().await
}

/// Reports `event` of the student's player for the track starting at
/// `section`; the status and every track.
async fn report(
    app: &App,
    started: &Started,
    section: &Value,
    event: Value,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/my/attempts/{}/tracks/{section}", started.attempt);
    let (status, tracks, _) = app
        .call("POST", &uri, Some(&started.student), Some(event))
        .await?;
    Ok((status, tracks))
}

/// The tracks of the attempt, read again as a reload does.
async fn tracks(app: &App, started: &Started) -> Result<Value, db::Error> {
    Ok(read(app, &started.student, started.attempt).await?.1["tracks"].clone())
}

#[tokio::test]
async fn the_listening_paper_plays_its_tracks_in_order() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let (_, view) = read(&app, &started.student, started.attempt).await?;
    let listening: Vec<&Value> = (view["sections"].as_array().ok_or("no sections")?.iter())
        .filter(|section| section["paper"] == "listening")
        .map(|section| &section["id"])
        .collect();
    let [part1, part4, part5] = listening[..] else {
        return Err(format!("three listening parts, got {listening:?}").into());
    };
    let found = &view["tracks"];
    assert_eq!(found[0]["section_ids"], json!([part1]));
    assert_eq!(found[1]["section_ids"], json!([part4, part5]));
    assert_eq!(
        (&found[0]["turn"], &found[1]["turn"]),
        (&json!("open"), &json!("waiting"))
    );
    assert_eq!(
        (&found[0]["plays"], &found[0]["locked"]),
        (&json!(1), &json!(true))
    );

    let start = json!({ "action": "start" });
    assert_eq!(
        report(&app, &started, part4, start.clone()).await?.0,
        StatusCode::CONFLICT
    );
    let (status, _) = report(&app, &started, part5, start.clone()).await?;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a track starts at its first part"
    );
    assert_eq!(
        report(&app, &started, part1, start.clone()).await?.0,
        StatusCode::OK
    );
    let ended = json!({ "action": "ended" });
    assert_eq!(
        report(&app, &started, part1, ended).await?.0,
        StatusCode::OK
    );
    let (status, after) = report(&app, &started, part4, start).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&after[0]["turn"], &after[1]["phase"]),
        (&json!("closed"), &json!("playing"))
    );
    app.stop().await
}

#[tokio::test]
async fn a_reload_does_not_reset_a_play_limit() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |body| body["papers"] = json!(["listening"])).await?;
    let first = tracks(&app, &started).await?[0]["section_id"].clone();
    let start = json!({ "action": "start" });
    assert_eq!(
        report(&app, &started, &first, start.clone()).await?.0,
        StatusCode::OK
    );
    let progress = json!({ "action": "progress", "position_ms": 42_000 });
    assert_eq!(
        report(&app, &started, &first, progress).await?.0,
        StatusCode::OK
    );

    // The page reloads in the middle of the play.
    let reloaded = tracks(&app, &started).await?;
    assert_eq!(
        (
            &reloaded[0]["phase"],
            &reloaded[0]["plays_started"],
            &reloaded[0]["position_ms"]
        ),
        (&json!("playing"), &json!(1), &json!(42_000))
    );
    assert_eq!(
        report(&app, &started, &first, start.clone()).await?.0,
        StatusCode::CONFLICT
    );
    let (status, resumed) = report(&app, &started, &first, json!({ "action": "resume" })).await?;
    assert_eq!(
        (status, &resumed[0]["plays_started"]),
        (StatusCode::OK, &json!(1))
    );
    let ended = json!({ "action": "ended" });
    assert_eq!(
        report(&app, &started, &first, ended).await?.0,
        StatusCode::OK
    );

    let reloaded = tracks(&app, &started).await?;
    assert_eq!(
        (&reloaded[0]["phase"], &reloaded[1]["turn"]),
        (&json!("ended"), &json!("open"))
    );
    let (status, _) = report(&app, &started, &first, start).await?;
    assert_eq!(status, StatusCode::CONFLICT, "its one play is spent");
    app.stop().await
}

#[tokio::test]
async fn a_failed_track_resumes_once_and_is_skipped_at_the_second_error() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |body| body["papers"] = json!(["listening"])).await?;
    let first = tracks(&app, &started).await?[0]["section_id"].clone();
    let error = json!({ "action": "error", "position_ms": 3_000 });
    let resume = json!({ "action": "resume" });
    assert_eq!(
        report(&app, &started, &first, json!({ "action": "start" }))
            .await?
            .0,
        StatusCode::OK
    );
    let (_, stopped) = report(&app, &started, &first, error.clone()).await?;
    assert_eq!(
        (&stopped[0]["phase"], &stopped[0]["position_ms"]),
        (&json!("stopped"), &json!(3_000))
    );
    let (_, resumed) = report(&app, &started, &first, resume.clone()).await?;
    assert_eq!(
        (&resumed[0]["phase"], &resumed[0]["plays_started"]),
        (&json!("playing"), &json!(1))
    );
    let (_, skipped) = report(&app, &started, &first, error).await?;
    assert_eq!(
        (&skipped[0]["phase"], &skipped[1]["turn"]),
        (&json!("skipped"), &json!("open"))
    );
    assert_eq!(
        report(&app, &started, &first, resume).await?.0,
        StatusCode::CONFLICT
    );
    app.stop().await
}

#[tokio::test]
async fn a_track_report_is_checked() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |_| {}).await?;
    let first = tracks(&app, &started).await?[0]["section_id"].clone();
    let far = json!({ "action": "progress", "position_ms": 86_400_001 });
    assert_eq!(
        report(&app, &started, &first, far).await?.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let start = json!({ "action": "start" });
    let unknown = json!(first.as_i64().unwrap_or_default() + 10_000);
    assert_eq!(
        report(&app, &started, &unknown, start.clone()).await?.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(act(&app, &started, "submit").await?.0, StatusCode::OK);
    assert_eq!(
        report(&app, &started, &first, start).await?.0,
        StatusCode::CONFLICT
    );
    app.stop().await
}

#[tokio::test]
async fn a_test_without_listening_has_no_tracks() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = start(&app, |body| body["papers"] = json!(["reading_writing"])).await?;
    assert_eq!(tracks(&app, &started).await?, json!([]));
    app.stop().await
}
