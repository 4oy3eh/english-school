//! Integration tests of lesson rooms: a real server on a local port and
//! WebSocket clients carrying the session cookie, as browsers would. The
//! room runs the made-up exam of `exam_fixture`, published first.

mod common;
mod exam_fixture;

use std::{net::SocketAddr, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::App;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use server::db;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{self, Message, client::IntoClientRequest},
};

/// A client's end of a room.
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// How long a test waits for a message it expects.
const WAIT: Duration = Duration::from_secs(5);

/// An app serving on a local port, with a published exam.
struct Served {
    app: App,
    addr: SocketAddr,
    exam_id: i64,
}

impl Served {
    async fn start() -> Result<Self, db::Error> {
        let app = App::start().await?;
        let exam_id = exam_fixture::import(&app).await?;
        let teacher = app.login("teacher").await?;
        let publish = format!("/api/exams/{exam_id}/publish");
        let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let router = app.router.clone();
        // Runs until the test's runtime stops.
        tokio::spawn(async move { axum::serve(listener, router).await });
        Ok(Self { app, addr, exam_id })
    }

    /// As the teacher: opens a room for `students` and returns its id.
    async fn open(&self, students: &[i64], control: &str, answers: &str) -> Result<i64, db::Error> {
        let teacher = self.app.login("teacher").await?;
        let body = json!({ "exam_id": self.exam_id, "student_ids": students,
                           "control": control, "answer_mode": answers });
        let (status, opened, _) = self
            .app
            .call("POST", "/api/lessons", Some(&teacher), Some(body))
            .await?;
        assert_eq!(status, StatusCode::CREATED, "{opened}");
        Ok(opened["id"].as_i64().ok_or("no lesson id")?)
    }

    /// Logs `username` in and joins room `lesson`.
    async fn join(&self, lesson: i64, username: &str) -> Result<Socket, db::Error> {
        let cookie = self.app.login(username).await?;
        Ok(connect(self.addr, lesson, Some(&cookie), None).await?)
    }
}

/// Opens the room's WebSocket with an optional cookie and `Origin`.
async fn connect(
    addr: SocketAddr,
    lesson: i64,
    cookie: Option<&str>,
    origin: Option<&str>,
) -> Result<Socket, tungstenite::Error> {
    let mut request = format!("ws://{addr}/api/lessons/{lesson}/ws").into_client_request()?;
    let headers = request.headers_mut();
    if let Some(cookie) = cookie {
        headers.insert(
            header::COOKIE,
            cookie.parse().map_err(tungstenite::Error::from)?,
        );
    }
    if let Some(origin) = origin {
        headers.insert(
            header::ORIGIN,
            origin.parse().map_err(tungstenite::Error::from)?,
        );
    }
    Ok(tokio_tungstenite::connect_async(request).await?.0)
}

/// The HTTP status a refused upgrade answered.
fn refused_status(result: Result<Socket, tungstenite::Error>) -> Option<StatusCode> {
    match result {
        Err(tungstenite::Error::Http(response)) => Some(response.status()),
        _ => None,
    }
}

/// Sends a client message.
async fn send(socket: &mut Socket, message: Value) -> Result<(), db::Error> {
    socket
        .send(Message::Text(message.to_string().into()))
        .await?;
    Ok(())
}

/// The next server message, as JSON.
async fn next(socket: &mut Socket) -> Result<Value, db::Error> {
    loop {
        let message = tokio::time::timeout(WAIT, socket.next())
            .await?
            .ok_or("the connection closed")??;
        if let Message::Text(text) = message {
            return Ok(serde_json::from_str(text.as_str())?);
        }
    }
}

/// Reads messages until a snapshot whose room matches `wanted`; returns
/// that room.
async fn room_where(
    socket: &mut Socket,
    wanted: impl Fn(&Value) -> bool,
) -> Result<Value, db::Error> {
    loop {
        let message = next(socket).await?;
        if message["type"] == "snapshot" && wanted(&message["room"]) {
            return Ok(message["room"].clone());
        }
    }
}

/// Reads messages until a refusal; returns its reason.
async fn refusal(socket: &mut Socket) -> Result<String, db::Error> {
    loop {
        let message = next(socket).await?;
        if message["type"] == "refused" {
            return Ok(message["reason"].as_str().unwrap_or_default().to_owned());
        }
    }
}

#[tokio::test]
async fn the_teachers_pause_reaches_the_student() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let lesson = served
        .open(&[served.app.student_id], "teacher", "shared")
        .await?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;

    send(&mut teacher, json!({ "type": "play", "position_ms": 1000 })).await?;
    room_where(&mut student, |room| room["audio"]["playing"] == true).await?;
    send(
        &mut teacher,
        json!({ "type": "pause", "position_ms": 5000 }),
    )
    .await?;
    let room = room_where(&mut student, |room| room["audio"]["playing"] == false).await?;
    assert_eq!(room["audio"]["position_ms"], 5000);
    served.app.stop().await
}

#[tokio::test]
async fn a_student_controls_only_when_the_teacher_allows_it() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let lesson = served
        .open(&[served.app.student_id], "teacher", "shared")
        .await?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;

    send(&mut student, json!({ "type": "go_to", "section_index": 1 })).await?;
    assert_eq!(
        refusal(&mut student).await?,
        "The teacher has control in this lesson."
    );
    send(
        &mut student,
        json!({ "type": "set_control", "control": "everyone" }),
    )
    .await?;
    assert_eq!(
        refusal(&mut student).await?,
        "Only the teacher can do this."
    );

    send(
        &mut teacher,
        json!({ "type": "set_control", "control": "everyone" }),
    )
    .await?;
    room_where(&mut student, |room| room["control"] == "everyone").await?;
    send(&mut student, json!({ "type": "go_to", "section_index": 1 })).await?;
    let room = room_where(&mut teacher, |room| room["section_index"] == 1).await?;
    assert_eq!(room["section_index"], 1);
    served.app.stop().await
}

#[tokio::test]
async fn a_reconnecting_student_gets_the_current_state() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let lesson = served
        .open(&[served.app.student_id], "teacher", "shared")
        .await?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let student = served.join(lesson, "student").await?;
    drop(student);

    send(&mut teacher, json!({ "type": "go_to", "section_index": 2 })).await?;
    send(&mut teacher, json!({ "type": "play", "position_ms": 3000 })).await?;
    room_where(&mut teacher, |room| room["audio"]["playing"] == true).await?;

    let mut again = served.join(lesson, "student").await?;
    let first = next(&mut again).await?;
    assert_eq!(first["type"], "snapshot");
    assert_eq!(first["room"]["section_index"], 2);
    assert_eq!(first["room"]["audio"]["playing"], true);
    assert!(first["room"]["audio"]["position_ms"].as_u64() >= Some(3000));
    served.app.stop().await
}

#[tokio::test]
async fn strangers_cannot_join() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let lesson = served
        .open(&[served.app.student_id], "teacher", "shared")
        .await?;
    let addr = served.addr;

    let other = served.app.login("other").await?;
    let not_invited = connect(addr, lesson, Some(&other), None).await;
    assert_eq!(refused_status(not_invited), Some(StatusCode::FORBIDDEN));
    let anonymous = connect(addr, lesson, None, None).await;
    assert_eq!(refused_status(anonymous), Some(StatusCode::UNAUTHORIZED));
    let student = served.app.login("student").await?;
    let other_site = connect(addr, lesson, Some(&student), Some("https://evil.example")).await;
    assert_eq!(refused_status(other_site), Some(StatusCode::FORBIDDEN));
    let same_site = connect(
        addr,
        lesson,
        Some(&student),
        Some(&format!("http://{addr}")),
    )
    .await;
    assert!(same_site.is_ok());
    let missing = connect(addr, lesson + 1, Some(&student), None).await;
    assert_eq!(refused_status(missing), Some(StatusCode::NOT_FOUND));
    served.app.stop().await
}

/// Id of the first item of the exam's first section (single choice, key B).
async fn first_item(served: &Served, lesson: i64) -> Result<i64, db::Error> {
    let student = served.app.login("student").await?;
    let uri = format!("/api/lessons/{lesson}/exam");
    let (status, exam, _) = served.app.call("GET", &uri, Some(&student), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(exam["sections"][0]["items"][0]["id"]
        .as_i64()
        .ok_or("no item id")?)
}

/// Sends the answer `value` to `item`.
async fn answer(socket: &mut Socket, item: i64, value: &str) -> Result<(), db::Error> {
    send(
        socket,
        json!({ "type": "answer", "item_id": item, "answer": value }),
    )
    .await
}

/// The lesson events of `item`: student, answer and correctness, by
/// student; every one without an FSRS grade and with a plausible time.
async fn lesson_events(app: &App, item: i64) -> Result<Vec<(i64, String, bool)>, db::Error> {
    let events = sqlx::query!(
        "SELECT student_id, answer, correct, grade, total_ms, response_ms FROM answer_events
         WHERE mode = 'lesson' AND exam_item_id = $1 ORDER BY student_id",
        item
    )
    .fetch_all(app.database.pool())
    .await?;
    assert!(
        events
            .iter()
            .all(|row| row.grade.is_none() && row.response_ms <= Some(row.total_ms))
    );
    Ok(events
        .into_iter()
        .map(|row| (row.student_id, row.answer, row.correct))
        .collect())
}

#[tokio::test]
async fn a_check_records_a_students_shared_answer() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let student_id = served.app.student_id;
    let lesson = served.open(&[student_id], "everyone", "shared").await?;
    let item = first_item(&served, lesson).await?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;

    answer(&mut student, item, "B").await?;
    room_where(&mut teacher, |room| {
        room["answers"].as_array().map(Vec::len) == Some(1)
    })
    .await?;
    send(&mut teacher, json!({ "type": "check" })).await?;
    let room = room_where(&mut student, |room| {
        room["checked_sections"]
            .as_array()
            .is_some_and(|ids| !ids.is_empty())
    })
    .await?;
    let shared = json!([{ "item_id": item, "user_id": student_id, "username": "student",
                          "answer": "B", "correct": true }]);
    assert_eq!(room["answers"], shared);
    answer(&mut student, item, "A").await?;
    assert_eq!(
        refusal(&mut student).await?,
        "This section is checked already."
    );
    assert_eq!(
        lesson_events(&served.app, item).await?,
        [(student_id, "B".to_owned(), true)]
    );
    served.app.stop().await
}

#[tokio::test]
async fn a_shared_answer_is_the_rooms() -> Result<(), db::Error> {
    let served = Served::start().await?;
    // `App::start` creates teacher, student and other in this order.
    let other_id = served.app.student_id + 1;
    let lesson = served
        .open(&[served.app.student_id, other_id], "everyone", "shared")
        .await?;
    let item = first_item(&served, lesson).await?;
    let mut student = served.join(lesson, "student").await?;
    let mut other = served.join(lesson, "other").await?;

    send(
        &mut student,
        json!({ "type": "answer", "item_id": item, "answer": "A" }),
    )
    .await?;
    room_where(&mut other, |room| room["answers"][0]["answer"] == "A").await?;
    send(
        &mut other,
        json!({ "type": "answer", "item_id": item, "answer": "B" }),
    )
    .await?;
    let room = room_where(&mut student, |room| room["answers"][0]["answer"] == "B").await?;
    assert_eq!(room["answers"].as_array().map(Vec::len), Some(1));
    assert_eq!(room["answers"][0]["username"], "other");
    served.app.stop().await
}

#[tokio::test]
async fn a_lesson_takes_no_answer_to_writing() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let lesson = served
        .open(&[served.app.student_id], "teacher", "shared")
        .await?;
    let student_cookie = served.app.login("student").await?;
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = served
        .app
        .call("GET", &uri, Some(&student_cookie), None)
        .await?;
    // Section 4 is the writing task of the made-up exam.
    let writing = exam["sections"][3]["items"][0]["id"]
        .as_i64()
        .ok_or("no item id")?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;

    send(&mut teacher, json!({ "type": "go_to", "section_index": 3 })).await?;
    room_where(&mut student, |room| room["section_index"] == 3).await?;
    answer(&mut student, writing, "Dear Ann, see you on Tuesday.").await?;
    assert_eq!(
        refusal(&mut student).await?,
        "This question is marked by a person, not in a lesson."
    );
    served.app.stop().await
}

/// Status of a `GET` of `uri` with the cookie of `username`.
async fn get_status(app: &App, uri: &str, username: &str) -> Result<StatusCode, db::Error> {
    let cookie = app.login(username).await?;
    let request = Request::get(uri)
        .header(header::COOKIE, cookie)
        .body(Body::empty())?;
    Ok(app.send(request).await?.status())
}

#[tokio::test]
async fn opening_a_room_needs_a_published_exam_and_students() -> Result<(), db::Error> {
    let app = App::start().await?;
    let exam_id = exam_fixture::import(&app).await?;
    let teacher = app.login("teacher").await?;
    let open = |students: Vec<i64>| {
        json!({ "exam_id": exam_id, "student_ids": students,
                "control": "teacher", "answer_mode": "shared" })
    };
    let (status, _, _) = app
        .call(
            "POST",
            "/api/lessons",
            Some(&teacher),
            Some(open(vec![app.student_id])),
        )
        .await?;
    assert_eq!(status, StatusCode::CONFLICT, "a draft cannot be used");

    let publish = format!("/api/exams/{exam_id}/publish");
    app.call("POST", &publish, Some(&teacher), None).await?;
    for students in [vec![], vec![app.teacher_id], vec![app.student_id, 999]] {
        let (status, _, _) = app
            .call(
                "POST",
                "/api/lessons",
                Some(&teacher),
                Some(open(students.clone())),
            )
            .await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{students:?}");
    }
    let student = app.login("student").await?;
    let (status, _, _) = app
        .call(
            "POST",
            "/api/lessons",
            Some(&student),
            Some(open(vec![app.student_id])),
        )
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn room_students_get_the_exam_and_its_files() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let app = &served.app;
    let asset = format!("/api/exams/{}/assets/talk.mp3", served.exam_id);
    assert_eq!(
        get_status(app, &asset, "student").await?,
        StatusCode::FORBIDDEN
    );

    let lesson = served.open(&[app.student_id], "teacher", "shared").await?;
    let student = app.login("student").await?;
    let (_, lessons, _) = app
        .call("GET", "/api/lessons", Some(&student), None)
        .await?;
    assert_eq!(lessons[0]["id"], lesson);
    assert_eq!(lessons[0]["teacher"], "teacher");
    let other = app.login("other").await?;
    let (_, none, _) = app.call("GET", "/api/lessons", Some(&other), None).await?;
    assert_eq!(none, json!([]));

    let exam = format!("/api/lessons/{lesson}/exam");
    assert_eq!(get_status(app, &exam, "student").await?, StatusCode::OK);
    assert_eq!(
        get_status(app, &exam, "other").await?,
        StatusCode::FORBIDDEN
    );
    assert_eq!(get_status(app, &asset, "student").await?, StatusCode::OK);
    assert_eq!(
        get_status(app, &asset, "other").await?,
        StatusCode::FORBIDDEN
    );

    // Once the teacher ends the lesson, the files are the teacher's again.
    let mut teacher = served.join(lesson, "teacher").await?;
    send(&mut teacher, json!({ "type": "end" })).await?;
    loop {
        if next(&mut teacher).await?["type"] == "ended" {
            break;
        }
    }
    assert_eq!(
        get_status(app, &asset, "student").await?,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        get_status(app, &exam, "student").await?,
        StatusCode::NOT_FOUND
    );
    served.app.stop().await
}

/// As the teacher: opens a mock exam of `paper`, 30 minutes, for
/// `students` at `pace`; its room and its on-site test.
async fn open_mock_exam(
    served: &Served,
    students: &[i64],
    pace: &str,
    paper: &str,
) -> Result<(i64, i64), db::Error> {
    let app = &served.app;
    let teacher = app.login("teacher").await?;
    let body = json!({ "exam_id": served.exam_id, "student_ids": students, "control": "teacher",
                       "answer_mode": "individual", "papers": [paper],
                       "minutes": 30, "pace": pace });
    let (status, opened, _) = app
        .call("POST", "/api/lessons", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED, "{opened}");
    let lesson = opened["id"].as_i64().ok_or("no lesson id")?;
    let (_, lessons, _) = app
        .call("GET", "/api/lessons", Some(&teacher), None)
        .await?;
    let test = (lessons.as_array().into_iter().flatten())
        .find(|each| each["id"] == lesson)
        .and_then(|each| each["assignment_id"].as_i64())
        .ok_or("no test")?;
    Ok((lesson, test))
}

/// A mock exam of Reading & Writing, 30 minutes, started: its room, its
/// on-site test, and the first two parts with their first items.
struct MockExam {
    lesson: i64,
    test: i64,
    parts: [(i64, i64); 2],
}

/// As the teacher: opens a mock exam for `students` at `pace` and presses
/// "Start now".
async fn start_mock_exam(
    served: &Served,
    students: &[i64],
    pace: &str,
) -> Result<MockExam, db::Error> {
    let app = &served.app;
    let teacher = app.login("teacher").await?;
    let (lesson, test) = open_mock_exam(served, students, pace, "reading_writing").await?;
    let start = format!("/api/assignments/{test}/start");
    let (status, _, _) = app.call("POST", &start, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = app.call("GET", &uri, Some(&teacher), None).await?;
    let part = |index: usize| -> Result<(i64, i64), db::Error> {
        let section = &exam["sections"][index];
        let ids = (section["id"].as_i64(), section["items"][0]["id"].as_i64());
        Ok((ids.0.ok_or("no section")?, ids.1.ok_or("no item")?))
    };
    Ok(MockExam {
        lesson,
        test,
        parts: [part(0)?, part(1)?],
    })
}

/// Joins test `test` as `username`; the attempt id.
async fn sit(served: &Served, test: i64, username: &str) -> Result<i64, db::Error> {
    let cookie = served.app.login(username).await?;
    let uri = format!("/api/my/assignments/{test}/join");
    let (status, joined, _) = served.app.call("POST", &uri, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::CREATED, "{joined}");
    Ok(joined["attempt_id"].as_i64().ok_or("no attempt")?)
}

/// Saves `value` as revision `revision` of the answer to `item` in
/// `username`'s attempt; the status.
async fn save(
    served: &Served,
    (attempt, username): (i64, &str),
    item: i64,
    value: &str,
    revision: i32,
) -> Result<StatusCode, db::Error> {
    let cookie = served.app.login(username).await?;
    let uri = format!("/api/my/attempts/{attempt}/answers/{item}");
    let body = json!({ "answer": value, "revision": revision });
    Ok(served
        .app
        .call("PUT", &uri, Some(&cookie), Some(body))
        .await?
        .0)
}

/// Shows part `section` in `username`'s attempt; the status.
async fn show(
    served: &Served,
    (attempt, username): (i64, &str),
    section: i64,
) -> Result<StatusCode, db::Error> {
    let cookie = served.app.login(username).await?;
    let uri = format!("/api/my/attempts/{attempt}/section");
    let body = json!({ "section_id": section });
    Ok(served
        .app
        .call("PUT", &uri, Some(&cookie), Some(body))
        .await?
        .0)
}

/// Moves the start of test `test` and of its attempts back by `interval`.
async fn age_test(app: &App, test: i64, interval: &str) -> Result<(), db::Error> {
    let pool = app.database.pool();
    sqlx::query("UPDATE assignments SET starts_at = starts_at - $2::interval WHERE id = $1")
        .bind(test)
        .bind(interval)
        .execute(pool)
        .await?;
    sqlx::query(
        "UPDATE exam_attempts SET started_at = started_at - $2::interval WHERE assignment_id = $1",
    )
    .bind(test)
    .bind(interval)
    .execute(pool)
    .await?;
    Ok(())
}

/// The progress row of student `user_id` in `room`.
fn progress_of(room: &Value, user_id: i64) -> Value {
    (room["progress"].as_array().into_iter().flatten())
        .find(|row| row["user_id"] == user_id)
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn a_mock_exam_shows_two_students_until_the_time_runs_out_for_both() -> Result<(), db::Error>
{
    let served = Served::start().await?;
    let (student_id, other_id) = (served.app.student_id, served.app.student_id + 1);
    let exam = start_mock_exam(&served, &[student_id, other_id], "student").await?;
    let mut teacher = served.join(exam.lesson, "teacher").await?;
    let mine = (sit(&served, exam.test, "student").await?, "student");
    let theirs = (sit(&served, exam.test, "other").await?, "other");
    let [(first, first_item), (second, second_item)] = exam.parts;

    assert_eq!(show(&served, mine, first).await?, StatusCode::OK);
    assert_eq!(
        save(&served, mine, first_item, "B", 1).await?,
        StatusCode::OK
    );
    assert_eq!(show(&served, theirs, second).await?, StatusCode::OK);
    assert_eq!(
        save(&served, theirs, second_item, "A", 1).await?,
        StatusCode::OK
    );
    let room = room_where(&mut teacher, |room| {
        progress_of(room, other_id)["answered"] == json!([{ "section_id": second, "count": 1 }])
    })
    .await?;
    let (row, other_row) = (progress_of(&room, student_id), progress_of(&room, other_id));
    assert_eq!(
        (&row["section_id"], &other_row["section_id"]),
        (&json!(first), &json!(second))
    );
    assert_eq!(
        row["answered"],
        json!([{ "section_id": first, "count": 1 }])
    );
    assert!(row["time"]["state"] == "running" && other_row["time"]["state"] == "running");

    // Three seconds before the end: the teacher's screen wakes at it.
    age_test(&served.app, exam.test, "29 minutes 57 seconds").await?;
    send(
        &mut teacher,
        json!({ "type": "set_pace", "pace": "student" }),
    )
    .await?;
    let time_up = json!({ "state": "finished", "ending": "time_up" });
    room_where(&mut teacher, |room| {
        progress_of(room, student_id)["time"] == time_up
            && progress_of(room, other_id)["time"] == time_up
    })
    .await?;
    // Past the seconds of grace for saves on the way.
    age_test(&served.app, exam.test, "1 minute").await?;
    assert_eq!(
        save(&served, mine, first_item, "A", 2).await?,
        StatusCode::CONFLICT
    );
    assert_eq!(server::results::sweep(served.app.database.pool()).await?, 2);
    served.app.stop().await
}

#[tokio::test]
async fn a_teacher_paced_mock_exam_takes_answers_only_in_the_part_shown() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let exam = start_mock_exam(&served, &[served.app.student_id], "teacher").await?;
    let mut teacher = served.join(exam.lesson, "teacher").await?;
    let mut student = served.join(exam.lesson, "student").await?;
    let mine = (sit(&served, exam.test, "student").await?, "student");
    let [(_, first_item), (_, second_item)] = exam.parts;

    assert_eq!(
        save(&served, mine, second_item, "A", 1).await?,
        StatusCode::LOCKED
    );
    assert_eq!(
        save(&served, mine, first_item, "B", 1).await?,
        StatusCode::OK
    );
    send(&mut student, json!({ "type": "go_to", "section_index": 1 })).await?;
    assert_eq!(
        refusal(&mut student).await?,
        "Only the teacher can do this."
    );
    answer(&mut student, first_item, "B").await?;
    assert_eq!(
        refusal(&mut student).await?,
        "In a mock exam the students answer in the test."
    );

    send(&mut teacher, json!({ "type": "go_to", "section_index": 1 })).await?;
    room_where(&mut student, |room| room["section_index"] == 1).await?;
    assert_eq!(
        save(&served, mine, second_item, "A", 1).await?,
        StatusCode::OK
    );
    assert_eq!(
        save(&served, mine, first_item, "A", 2).await?,
        StatusCode::LOCKED
    );
    send(
        &mut teacher,
        json!({ "type": "set_pace", "pace": "student" }),
    )
    .await?;
    let room = room_where(&mut student, |room| room["pace"] == "student").await?;
    // The students' view carries no progress.
    assert_eq!(room["progress"], json!([]));
    assert_eq!(
        save(&served, mine, first_item, "A", 2).await?,
        StatusCode::OK
    );
    served.app.stop().await
}

#[tokio::test]
async fn stop_the_exam_hands_in_every_running_attempt_and_closes_the_test() -> Result<(), db::Error>
{
    let served = Served::start().await?;
    let (student_id, other_id) = (served.app.student_id, served.app.student_id + 1);
    let (lesson, test) = open_mock_exam(
        &served,
        &[student_id, other_id],
        "student",
        "reading_writing",
    )
    .await?;
    let teacher = served.app.login("teacher").await?;
    let stop = format!("/api/assignments/{test}/stop");
    // Not started yet: nothing to stop.
    let (status, _, _) = served.app.call("POST", &stop, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let start = format!("/api/assignments/{test}/start");
    served
        .app
        .call("POST", &start, Some(&teacher), None)
        .await?;
    let mine = (sit(&served, test, "student").await?, "student");
    let mut student = served.join(lesson, "student").await?;

    let (status, stopped, _) = served.app.call("POST", &stop, Some(&teacher), None).await?;
    assert_eq!(
        (status, stopped),
        (StatusCode::OK, json!({ "handed_in": 1 }))
    );
    room_where(&mut student, |room| room["stopped"] == true).await?;
    let (_, again, _) = served.app.call("POST", &stop, Some(&teacher), None).await?;
    assert_eq!(again, json!({ "handed_in": 0 }));
    let first_item = first_item_as_teacher(&served, lesson).await?;
    assert_eq!(
        save(&served, mine, first_item, "B", 1).await?,
        StatusCode::CONFLICT
    );
    // `other` never joined: the stop shut the test for them too.
    let other = served.app.login("other").await?;
    let join = format!("/api/my/assignments/{test}/join");
    let (status, _, _) = served.app.call("POST", &join, Some(&other), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, mine_listed, _) = (served.app)
        .call("GET", "/api/my/assignments", Some(&other), None)
        .await?;
    assert_eq!(mine_listed, json!([]));
    let student_cookie = served.app.login("student").await?;
    let (status, _, _) = (served.app)
        .call("POST", &stop, Some(&student_cookie), None)
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    served.app.stop().await
}

/// The first item of the first part of lesson `lesson`, as its teacher
/// gets the exam.
async fn first_item_as_teacher(served: &Served, lesson: i64) -> Result<i64, db::Error> {
    let teacher = served.app.login("teacher").await?;
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = served.app.call("GET", &uri, Some(&teacher), None).await?;
    Ok(exam["sections"][0]["items"][0]["id"]
        .as_i64()
        .ok_or("no item")?)
}

/// As the teacher: creates a test of Reading & Writing of `kind` for the
/// student, an on-site one waiting for "Start now"; its id.
async fn planned_test(served: &Served, kind: &str) -> Result<i64, db::Error> {
    let app = &served.app;
    let teacher = app.login("teacher").await?;
    let window = |at: &str| {
        if kind == "window" {
            json!(at)
        } else {
            Value::Null
        }
    };
    let body = json!({ "title": "A2 Key on Friday", "exam_id": served.exam_id,
                       "papers": ["reading_writing"], "minutes": null, "kind": kind,
                       "opens_at": window("2026-01-01T09:00:00Z"),
                       "closes_at": window("2026-01-01T10:00:00Z"), "starts_at": null,
                       "students": [{ "student_id": app.student_id, "extra_minutes": 0 }] });
    let (status, created, _) = app
        .call("POST", "/api/assignments", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    Ok(created["id"].as_i64().ok_or("no test")?)
}

#[tokio::test]
async fn an_on_site_test_from_tests_opens_one_room() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let app = &served.app;
    let teacher = app.login("teacher").await?;
    let test = planned_test(&served, "on_site").await?;
    let open = format!("/api/assignments/{test}/lesson");

    let (status, opened, _) = app.call("POST", &open, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CREATED);
    let (status, again, _) = app.call("POST", &open, Some(&teacher), None).await?;
    assert_eq!((status, &again), (StatusCode::OK, &opened));
    let lesson = opened["id"].as_i64().ok_or("no lesson")?;
    let mut student = served.join(lesson, "student").await?;
    let room = room_where(&mut student, |_| true).await?;
    assert_eq!(
        (&room["assignment_id"], &room["answer_mode"]),
        (&json!(test), &json!("individual"))
    );
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = app.call("GET", &uri, Some(&teacher), None).await?;
    let skills: Vec<Value> = (exam["sections"].as_array().into_iter().flatten())
        .map(|section| section["skill"].clone())
        .collect();
    assert!(
        !skills.is_empty() && skills.iter().all(|skill| skill != "listening"),
        "{skills:?}"
    );
    served.app.stop().await
}

#[tokio::test]
async fn only_an_on_site_test_opens_a_room() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let teacher = served.app.login("teacher").await?;
    let window = planned_test(&served, "window").await?;
    for (test, status) in [
        (window, StatusCode::CONFLICT),
        (window + 100, StatusCode::NOT_FOUND),
    ] {
        let open = format!("/api/assignments/{test}/lesson");
        assert_eq!(
            served
                .app
                .call("POST", &open, Some(&teacher), None)
                .await?
                .0,
            status
        );
    }
    served.app.stop().await
}

/// Sends the teacher's player event `event` for the track at `section`.
async fn track(socket: &mut Socket, section: i64, event: Value) -> Result<(), db::Error> {
    send(
        socket,
        json!({ "type": "track", "section_id": section, "event": event }),
    )
    .await
}

#[tokio::test]
async fn the_teachers_player_plays_a_mock_exams_recording_by_the_rules() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let (lesson, _) =
        open_mock_exam(&served, &[served.app.student_id], "student", "listening").await?;
    let teacher_cookie = served.app.login("teacher").await?;
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = served
        .app
        .call("GET", &uri, Some(&teacher_cookie), None)
        .await?;
    let part = exam["sections"][0]["id"].as_i64().ok_or("no section")?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;
    let room = room_where(&mut student, |_| true).await?;
    assert_eq!(
        (
            &room["tracks"][0]["section_id"],
            &room["tracks"][0]["phase"],
            &room["tracks"][0]["turn"]
        ),
        (&json!(part), &json!("ready"), &json!("open"))
    );

    track(&mut teacher, part, json!({ "action": "start" })).await?;
    room_where(&mut student, |room| {
        room["tracks"][0]["phase"] == "playing" && room["tracks"][0]["plays_started"] == 1
    })
    .await?;
    track(&mut teacher, part, json!({ "action": "ended" })).await?;
    room_where(&mut student, |room| room["tracks"][0]["phase"] == "ended").await?;
    track(&mut teacher, part, json!({ "action": "start" })).await?;
    assert_eq!(
        refusal(&mut teacher).await?,
        "This recording has no plays left."
    );
    send(&mut teacher, json!({ "type": "play", "position_ms": 0 })).await?;
    assert_eq!(
        refusal(&mut teacher).await?,
        "In a mock exam the recordings follow the exam's rules."
    );
    track(&mut student, part, json!({ "action": "start" })).await?;
    assert_eq!(
        refusal(&mut student).await?,
        "Only the teacher can do this."
    );

    served.app.stop().await
}

#[tokio::test]
async fn on_site_the_students_own_player_plays_nothing() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let app = &served.app;
    let (lesson, test) = open_mock_exam(&served, &[app.student_id], "student", "listening").await?;
    let teacher = app.login("teacher").await?;
    let (_, exam, _) = app
        .call(
            "GET",
            &format!("/api/lessons/{lesson}/exam"),
            Some(&teacher),
            None,
        )
        .await?;
    let part = exam["sections"][0]["id"].as_i64().ok_or("no section")?;
    let start = format!("/api/assignments/{test}/start");
    assert_eq!(
        app.call("POST", &start, Some(&teacher), None).await?.0,
        StatusCode::NO_CONTENT
    );
    let attempt = sit(&served, test, "student").await?;
    let student = app.login("student").await?;

    let report = format!("/api/my/attempts/{attempt}/tracks/{part}");
    let start_play = Some(json!({ "action": "start" }));
    assert_eq!(
        app.call("POST", &report, Some(&student), start_play)
            .await?
            .0,
        StatusCode::CONFLICT
    );
    let (_, view, _) = app
        .call(
            "GET",
            &format!("/api/my/attempts/{attempt}"),
            Some(&student),
            None,
        )
        .await?;
    assert_eq!(view["tracks"], json!([]));
    assert_eq!(view["on_site"], json!(true));
    served.app.stop().await
}

/// The item counts of the parts of room `lesson`'s exam as `username`
/// gets it.
async fn items_seen(served: &Served, lesson: i64, username: &str) -> Result<Vec<usize>, db::Error> {
    let cookie = served.app.login(username).await?;
    let uri = format!("/api/lessons/{lesson}/exam");
    let (_, exam, _) = served.app.call("GET", &uri, Some(&cookie), None).await?;
    Ok((exam["sections"].as_array().into_iter().flatten())
        .map(|section| section["items"].as_array().map_or(0, Vec::len))
        .collect())
}

/// Stops test `test` as the teacher.
async fn stop_test(served: &Served, test: i64) -> Result<(), db::Error> {
    let teacher = served.app.login("teacher").await?;
    let stop = format!("/api/assignments/{test}/stop");
    let (status, _, _) = served.app.call("POST", &stop, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn a_mock_exam_is_checked_once_everyone_finished_and_no_one_joins_after()
-> Result<(), db::Error> {
    let served = Served::start().await?;
    let (student_id, other_id) = (served.app.student_id, served.app.student_id + 1);
    let exam = start_mock_exam(&served, &[student_id, other_id], "student").await?;
    let mine = (sit(&served, exam.test, "student").await?, "student");
    assert_eq!(
        save(&served, mine, exam.parts[0].1, "B", 1).await?,
        StatusCode::OK
    );
    let mut teacher = served.join(exam.lesson, "teacher").await?;

    send(&mut teacher, json!({ "type": "check" })).await?;
    assert_eq!(
        refusal(&mut teacher).await?,
        "Check the answers once every student has finished."
    );
    // Handed in by the student, not stopped: the test itself stays open.
    let cookie = served.app.login("student").await?;
    let submit = format!("/api/my/attempts/{}/submit", mine.0);
    let (status, _, _) = served
        .app
        .call("POST", &submit, Some(&cookie), None)
        .await?;
    assert!(status.is_success(), "{status}");
    send(&mut teacher, json!({ "type": "check" })).await?;
    let part = exam.parts[0].0;
    room_where(&mut teacher, |room| {
        room["checked_sections"] == json!([part])
    })
    .await?;
    // More minutes would reopen the attempt while the keys are shown.
    let teacher_cookie = served.app.login("teacher").await?;
    let give = format!("/api/assignments/{}/students/{student_id}/time", exam.test);
    let (status, _, _) = (served.app)
        .call(
            "POST",
            &give,
            Some(&teacher_cookie),
            Some(json!({ "minutes": 5 })),
        )
        .await?;
    assert_eq!(status, StatusCode::CONFLICT);
    // `other` never joined: after the keys were shown, the test stays shut.
    let cookie = served.app.login("other").await?;
    let join = format!("/api/my/assignments/{}/join", exam.test);
    let (status, _, _) = served.app.call("POST", &join, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    served.app.stop().await
}

#[tokio::test]
async fn a_check_shows_the_teacher_every_answer_and_a_student_their_own() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let (student_id, other_id) = (served.app.student_id, served.app.student_id + 1);
    let exam = start_mock_exam(&served, &[student_id, other_id], "student").await?;
    let (part, item) = exam.parts[0];
    let mine = (sit(&served, exam.test, "student").await?, "student");
    let theirs = (sit(&served, exam.test, "other").await?, "other");
    save(&served, mine, item, "B", 1).await?;
    save(&served, theirs, item, "A", 1).await?;
    // No key reaches a student before its part is checked.
    assert!(
        items_seen(&served, exam.lesson, "student")
            .await?
            .iter()
            .all(|count| *count == 0)
    );
    stop_test(&served, exam.test).await?;
    let mut teacher = served.join(exam.lesson, "teacher").await?;
    send(&mut teacher, json!({ "type": "check" })).await?;

    let seen = room_where(&mut teacher, |room| {
        room["answers"].as_array().is_some_and(|all| all.len() == 2)
    })
    .await?;
    let marks: Vec<(Value, Value)> = (seen["answers"].as_array().into_iter().flatten())
        .map(|answer| (answer["user_id"].clone(), answer["correct"].clone()))
        .collect();
    assert_eq!(
        marks,
        [
            (json!(student_id), json!(true)),
            (json!(other_id), json!(false))
        ]
    );
    let mut student = served.join(exam.lesson, "student").await?;
    let own = room_where(&mut student, |room| {
        room["checked_sections"] == json!([part])
    })
    .await?;
    assert_eq!(own["answers"].as_array().map(Vec::len), Some(1));
    assert_eq!(own["answers"][0]["user_id"], json!(student_id));
    let counts = items_seen(&served, exam.lesson, "student").await?;
    assert!(counts.first().is_some_and(|count| *count > 0));
    assert!(counts.iter().skip(1).all(|count| *count == 0));
    served.app.stop().await
}
