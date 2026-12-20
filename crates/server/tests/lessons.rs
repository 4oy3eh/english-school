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
        .open(&[served.app.student_id], "teacher", "individual")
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
        .open(&[served.app.student_id], "teacher", "individual")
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
        .open(&[served.app.student_id], "teacher", "individual")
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
async fn a_check_records_each_students_answer() -> Result<(), db::Error> {
    let served = Served::start().await?;
    let (student_id, teacher_id) = (served.app.student_id, served.app.teacher_id);
    // `App::start` creates teacher, student and other in this order.
    let other_id = student_id + 1;
    let lesson = served
        .open(&[student_id, other_id], "teacher", "individual")
        .await?;
    let item = first_item(&served, lesson).await?;
    let mut teacher = served.join(lesson, "teacher").await?;
    let mut student = served.join(lesson, "student").await?;
    let mut other = served.join(lesson, "other").await?;

    answer(&mut teacher, item, "B").await?;
    assert_eq!(
        refusal(&mut teacher).await?,
        "Students answer for themselves in this lesson."
    );
    answer(&mut student, item, "B").await?;
    answer(&mut other, item, "A").await?;
    let room = room_where(&mut teacher, |room| {
        room["answers"].as_array().map(Vec::len) == Some(2)
    })
    .await?;
    assert_eq!(room["people"][0]["user_id"], teacher_id);

    send(&mut teacher, json!({ "type": "check" })).await?;
    let checked = |room: &Value| {
        room["checked_sections"]
            .as_array()
            .is_some_and(|ids| !ids.is_empty())
    };
    let room = room_where(&mut student, checked).await?;
    // A student sees only their own answer, now marked.
    let own = json!([{ "item_id": item, "user_id": student_id, "username": "student",
                       "answer": "B", "correct": true }]);
    assert_eq!(room["answers"], own);
    answer(&mut other, item, "B").await?;
    assert_eq!(
        refusal(&mut other).await?,
        "This section is checked already."
    );

    let saved = lesson_events(&served.app, item).await?;
    assert_eq!(
        saved,
        [
            (student_id, "B".to_owned(), true),
            (other_id, "A".to_owned(), false)
        ]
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
        .open(&[served.app.student_id], "teacher", "individual")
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

    let lesson = served
        .open(&[app.student_id], "teacher", "individual")
        .await?;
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
