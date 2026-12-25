//! Integration tests of picking one's name from a test's list (step 5.1i)
//! by the test's link (owner, 2026-12-25): a student created without a
//! password takes their name with a new one, nobody else can take it, a
//! teacher frees it, and the list is open only inside the test's window.
//! The link reads well and is not guessable; the teacher renames it or
//! draws new words; an address that tries too many unknown links waits.

mod assignment_fixture;
mod common;
mod exam_fixture;

use std::net::SocketAddr;

use assignment_fixture::{at, create, join, open_test, published_exam};
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::{assignments, db, link_throttle::FREE_MISSES};

/// A student without a password, created by the teacher; returns their id.
async fn unclaimed_student(app: &App, teacher: &str, name: &str) -> Result<i64, db::Error> {
    let body = json!({ "username": name });
    let (status, created, _) = app
        .call("POST", "/api/students", Some(teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    created["id"].as_i64().ok_or_else(|| "no id".into())
}

/// The test `id` as the teacher's list shows it.
async fn listed_test(app: &App, teacher: &str, id: i64) -> Result<Value, db::Error> {
    let (status, tests, _) = app
        .call("GET", "/api/assignments", Some(teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    (tests.as_array().ok_or("no list")?.iter())
        .find(|test| test["id"] == id)
        .cloned()
        .ok_or_else(|| format!("test {id} is not listed").into())
}

/// The link of test `id`, as the teacher's list shows it.
async fn link_of(app: &App, teacher: &str, id: i64) -> Result<String, db::Error> {
    let test = listed_test(app, teacher, id).await?;
    Ok(test["link"].as_str().ok_or("no link")?.to_owned())
}

/// Picks `student_id` on the test of `link` with `password`: the status and
/// the session cookie.
async fn claim(
    app: &App,
    link: &str,
    student_id: i64,
    password: &str,
) -> Result<(StatusCode, Option<String>), db::Error> {
    let uri = format!("/api/links/{link}/claim");
    let body = json!({ "student_id": student_id, "password": password });
    let (status, _, cookie) = app.call("POST", &uri, None, Some(body)).await?;
    Ok((status, cookie))
}

/// Logs `username` in with `password`: the status.
async fn login(app: &App, username: &str, password: &str) -> Result<StatusCode, db::Error> {
    let body = json!({ "username": username, "password": password });
    Ok(app.call("POST", "/api/login", None, Some(body)).await?.0)
}

/// Looks up the names of `link` from the socket address `peer` with an
/// optional `X-Forwarded-For`: the status.
async fn names_from(
    app: &App,
    peer: &str,
    forwarded: Option<&str>,
    link: &str,
) -> Result<StatusCode, db::Error> {
    let peer: SocketAddr = peer.parse()?;
    let mut request = Request::get(format!("/api/links/{link}"));
    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }
    let mut request = request.body(Body::empty())?;
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = app.send(request).await?;
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        assert!(response.headers().contains_key(header::RETRY_AFTER));
    }
    Ok(response.status())
}

#[tokio::test]
async fn a_student_takes_their_name_once_and_logs_in_with_the_password() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna Petrova").await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let link = link_of(&app, &teacher, id).await?;
    let list = format!("/api/links/{link}");

    // Without a password the name logs in with nothing.
    assert_eq!(
        login(&app, "Anna Petrova", "").await?,
        StatusCode::UNAUTHORIZED
    );
    let (status, names, _) = app.call("GET", &list, None, None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        names["students"],
        json!([{ "id": anna, "name": "Anna Petrova", "taken": false }])
    );

    assert_eq!(
        claim(&app, &link, anna, "short").await?.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, cookie) = claim(&app, &link, anna, "anna-secret").await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let cookie = cookie.ok_or("no session cookie")?;
    let (status, _) = join(&app, &cookie, id).await?;
    assert_eq!(status, StatusCode::CREATED);

    // Taken: nobody takes it again, and the list says so.
    assert_eq!(
        claim(&app, &link, anna, "another-one").await?.0,
        StatusCode::CONFLICT
    );
    let (_, names, _) = app.call("GET", &list, None, None).await?;
    assert_eq!(names["students"][0]["taken"], true);
    assert_eq!(
        login(&app, "anna petrova", "anna-secret").await?,
        StatusCode::NO_CONTENT
    );
    app.stop().await
}

#[tokio::test]
async fn a_teacher_frees_a_name_taken_by_mistake() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna").await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let link = link_of(&app, &teacher, id).await?;
    let (_, cookie) = claim(&app, &link, anna, "not-annas").await?;
    let cookie = cookie.ok_or("no session cookie")?;

    let free = format!("/api/students/{anna}/password");
    let (status, _, _) = app.call("DELETE", &free, Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = app.call("DELETE", &free, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The session of whoever took it ends; the real Anna takes it now.
    let (status, _, _) = app.call("GET", "/api/me", Some(&cookie), None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, students, _) = app
        .call("GET", "/api/students", Some(&teacher), None)
        .await?;
    let listed: Vec<&Value> = (students.as_array().ok_or("no list")?.iter())
        .filter(|student| student["id"] == anna)
        .collect();
    assert_eq!(listed[0]["has_password"], false);
    assert_eq!(
        claim(&app, &link, anna, "annas-own").await?.0,
        StatusCode::NO_CONTENT
    );
    let (status, _, _) = app
        .call(
            "DELETE",
            "/api/students/999999/password",
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn the_list_is_open_only_inside_the_window_and_to_its_students() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna").await?;
    let boris = unclaimed_student(&app, &teacher, "Boris").await?;
    let open = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;
    let open = link_of(&app, &teacher, open).await?;
    let mut later = open_test(&app, exam_id, &[anna]).await?;
    later["opens_at"] = json!(at(&app, "1 day").await?);
    later["closes_at"] = json!(at(&app, "2 days").await?);
    let later = create(&app, &teacher, later).await?;
    let later = link_of(&app, &teacher, later).await?;

    let (status, _, _) = app
        .call("GET", &format!("/api/links/{later}"), None, None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        claim(&app, &later, anna, "anna-secret").await?.0,
        StatusCode::NOT_FOUND
    );
    // Boris is not on the test: his name is not taken through it.
    assert_eq!(
        claim(&app, &open, boris, "boris-secret").await?.0,
        StatusCode::NOT_FOUND
    );
    // A teacher's account is never on a list.
    assert_eq!(
        claim(&app, &open, app.teacher_id, "teacher-new").await?.0,
        StatusCode::NOT_FOUND
    );
    app.stop().await
}

#[tokio::test]
async fn the_list_is_never_found_by_the_tests_id() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let anna = unclaimed_student(&app, &teacher, "Anna").await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[anna]).await?).await?;

    for uri in [format!("/api/pick/{id}"), format!("/api/links/{id}")] {
        let (status, _, _) = app.call("GET", &uri, None, None).await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
    let body = json!({ "student_id": anna, "password": common::PASSWORD });
    let uri = format!("/api/pick/{id}/claim");
    let (status, _, _) = app.call("POST", &uri, None, Some(body)).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

/// The status of the names of `link`, asked anonymously.
async fn status_of(app: &App, link: &str) -> Result<StatusCode, db::Error> {
    let (status, _, _) = app
        .call("GET", &format!("/api/links/{link}"), None, None)
        .await?;
    Ok(status)
}

/// The season of the window of test `id`, as its link starts.
async fn season_of(app: &App, id: i64) -> Result<String, db::Error> {
    let (year, month): (i32, i32) = sqlx::query_as(
        "SELECT extract(year FROM opens_at AT TIME ZONE 'UTC')::int,
                extract(month FROM opens_at AT TIME ZONE 'UTC')::int
         FROM assignments WHERE id = $1",
    )
    .bind(id)
    .fetch_one(app.database.pool())
    .await?;
    Ok(assignments::season(year, u32::try_from(month)?))
}

#[tokio::test]
async fn a_link_is_the_season_the_name_and_two_words() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let mut named = open_test(&app, exam_id, &[]).await?;
    named["link_name"] = json!(" A2-0900 ");
    let (status, created, _) = app
        .call("POST", "/api/assignments", Some(&teacher), Some(named))
        .await?;
    assert_eq!(status, StatusCode::CREATED);
    let link = created["link"].as_str().ok_or("no link")?;
    let season = season_of(&app, created["id"].as_i64().ok_or("no id")?).await?;
    let words = (link.strip_prefix(&format!("{season}/a2-0900-")))
        .ok_or_else(|| format!("{link} is not of {season} and a2-0900"))?;
    let words: Vec<&str> = words.split('-').collect();
    assert_eq!(words.len(), 2, "{link}");
    assert_ne!(words[0], words[1]);
    assert!(
        words
            .iter()
            .all(|word| word.bytes().all(|b| b.is_ascii_lowercase()))
    );

    // Without a name the exam's level names it.
    let id = create(&app, &teacher, open_test(&app, exam_id, &[]).await?).await?;
    let listed = listed_test(&app, &teacher, id).await?;
    assert_eq!(listed["link_name"], "a2");
    let link = listed["link"].as_str().ok_or("no link")?;
    assert!(link.starts_with(&format!("{season}/a2-")), "{link}");
    app.stop().await
}

#[tokio::test]
async fn a_wrong_link_name_is_refused_and_an_on_site_test_has_no_link() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    for wrong in ["a2 0900", "-a2", "a2_1", "группа"] {
        let mut body = open_test(&app, exam_id, &[]).await?;
        body["link_name"] = json!(wrong);
        let (status, _, _) = app
            .call("POST", "/api/assignments", Some(&teacher), Some(body))
            .await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}");
    }
    let mut on_site = open_test(&app, exam_id, &[]).await?;
    on_site["kind"] = json!("on_site");
    on_site["opens_at"] = Value::Null;
    on_site["closes_at"] = Value::Null;
    let (_, created, _) = app
        .call("POST", "/api/assignments", Some(&teacher), Some(on_site))
        .await?;
    assert_eq!(created["link"], Value::Null);
    let renew = format!("/api/assignments/{}/link", created["id"]);
    let (status, _, _) = app.call("POST", &renew, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn the_teacher_renames_a_link_and_draws_new_words() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let mut body = open_test(&app, exam_id, &[]).await?;
    let id = create(&app, &teacher, body.clone()).await?;
    let first = link_of(&app, &teacher, id).await?;
    let uri = format!("/api/assignments/{id}");

    // A change without a name, or with the same one, keeps the link, also
    // when the window moves.
    body["closes_at"] = json!(at(&app, "3 hours").await?);
    let (status, _, _) = app
        .call("PUT", &uri, Some(&teacher), Some(body.clone()))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    body["link_name"] = json!("a2");
    app.call("PUT", &uri, Some(&teacher), Some(body.clone()))
        .await?;
    assert_eq!(link_of(&app, &teacher, id).await?, first);

    // A new name is a new link; the old one is unknown.
    body["link_name"] = json!("b1-1630");
    let (status, _, _) = app
        .call("PUT", &uri, Some(&teacher), Some(body.clone()))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let renamed = link_of(&app, &teacher, id).await?;
    assert!(renamed.contains("/b1-1630-"), "{renamed}");
    assert_eq!(status_of(&app, &first).await?, StatusCode::NOT_FOUND);
    assert_eq!(status_of(&app, &renamed).await?, StatusCode::OK);

    // New words keep the name.
    let renew = format!("/api/assignments/{id}/link");
    let (status, _, _) = app.call("POST", &renew, None, None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, renewed, _) = app.call("POST", &renew, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    let renewed = renewed["link"].as_str().ok_or("no link")?;
    assert_ne!(renewed, renamed);
    assert!(renewed.contains("/b1-1630-"), "{renewed}");
    assert_eq!(link_of(&app, &teacher, id).await?, renewed);
    assert_eq!(status_of(&app, &renamed).await?, StatusCode::NOT_FOUND);

    // Turned into an on-site test, it loses the link.
    body["kind"] = json!("on_site");
    body["opens_at"] = Value::Null;
    body["closes_at"] = Value::Null;
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(body)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(listed_test(&app, &teacher, id).await?["link"], Value::Null);
    app.stop().await
}

#[tokio::test]
async fn a_test_saved_before_links_gets_one_at_the_start() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[]).await?).await?;
    sqlx::query("UPDATE assignments SET link = NULL, link_name = NULL")
        .execute(app.database.pool())
        .await?;

    assert_eq!(
        assignments::give_missing_links(app.database.pool()).await?,
        1
    );
    let listed = listed_test(&app, &teacher, id).await?;
    assert_eq!(listed["link_name"], "a2");
    let link = link_of(&app, &teacher, id).await?;
    assert_eq!(status_of(&app, &link).await?, StatusCode::OK);
    assert_eq!(
        assignments::give_missing_links(app.database.pool()).await?,
        0
    );
    app.stop().await
}

#[tokio::test]
async fn an_address_that_tries_too_many_unknown_links_waits() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = published_exam(&app, &teacher).await?;
    let id = create(&app, &teacher, open_test(&app, exam_id, &[]).await?).await?;
    let link = link_of(&app, &teacher, id).await?;
    let guesser = "192.168.1.20:50000";

    // A link that exists, or one not open yet, is never a miss.
    for _ in 0..FREE_MISSES {
        assert_eq!(
            names_from(&app, guesser, None, &link).await?,
            StatusCode::OK
        );
    }
    for guess in 0..FREE_MISSES {
        let wrong = format!("winter-2026/a2-guess-{guess}");
        let status = names_from(&app, guesser, None, &wrong).await?;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    // Past the limit every link waits, the real one too, and the claim.
    assert_eq!(
        names_from(&app, guesser, None, "winter-2026/a2-one-more").await?,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        names_from(&app, guesser, None, &link).await?,
        StatusCode::TOO_MANY_REQUESTS
    );
    let mut claim = Request::post(format!("/api/links/{link}/claim"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "student_id": 1, "password": common::PASSWORD }).to_string(),
        ))?;
    claim
        .extensions_mut()
        .insert(ConnectInfo(guesser.parse::<SocketAddr>()?));
    assert_eq!(
        app.send(claim).await?.status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    // Another address, a classmate, looks as before.
    assert_eq!(
        names_from(&app, "192.168.1.21:50000", None, &link).await?,
        StatusCode::OK
    );
    app.stop().await
}

#[tokio::test]
async fn the_forwarded_address_counts_only_behind_the_local_proxy() -> Result<(), db::Error> {
    let app = App::start().await?;
    let guess = "winter-2026/a2-nobody-here";

    // A direct client cannot dodge the limit by writing the header.
    for round in 0..FREE_MISSES {
        let forged = format!("10.0.0.{round}");
        let status = names_from(&app, "192.168.1.20:50000", Some(&forged), guess).await?;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    assert_eq!(
        names_from(&app, "192.168.1.20:50000", Some("10.0.0.99"), guess).await?,
        StatusCode::TOO_MANY_REQUESTS
    );

    // Behind the proxy (loopback) each forwarded address counts on its own.
    for _ in 0..FREE_MISSES {
        let status = names_from(&app, "127.0.0.1:40000", Some("203.0.113.7"), guess).await?;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let proxied =
        |forwarded: &'static str| names_from(&app, "127.0.0.1:40000", Some(forwarded), guess);
    assert_eq!(
        proxied("198.51.100.1, 203.0.113.7").await?,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(proxied("203.0.113.8").await?, StatusCode::NOT_FOUND);
    app.stop().await
}
