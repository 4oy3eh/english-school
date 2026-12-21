//! Integration tests of exams: an exam file is imported as a draft, a
//! teacher previews it with the answers, gets its files, publishes and
//! unpublishes it, sets the minutes of its papers and deletes it while no
//! student answered it; students cannot reach any of it, and a broken
//! import stores nothing.
//!
//! The exam is made up and written at run time: the Cambridge papers are
//! never committed to the public repository.

mod common;
mod exam_fixture;

use std::path::Path;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::App;
use exam_fixture::{RECORDING, exam_file, import, write_exam};
use serde_json::json;
use server::{
    db,
    exams::{ImportError, import_exam},
};

/// `GET` of `uri` with the cookie and optional headers; status and body.
async fn get_bytes(
    app: &App,
    uri: &str,
    cookie: &str,
    range: Option<&str>,
) -> Result<(StatusCode, Vec<u8>), db::Error> {
    let mut request = Request::get(uri).header(header::COOKIE, cookie);
    if let Some(range) = range {
        request = request.header(header::RANGE, range);
    }
    let response = app.send(request.body(Body::empty())?).await?;
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    Ok((status, bytes.to_vec()))
}

#[tokio::test]
async fn a_teacher_previews_an_imported_draft_with_its_answers() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;

    let (status, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        exams,
        json!([{ "id": id, "title": "Made-up A2 test", "level": "A2_KEY",
                 "status": "draft", "year": null, "sections": 8, "answered": false,
                 "papers": [{ "paper": "reading_writing", "minutes": 60 },
                            { "paper": "listening", "minutes": 35 }] }])
    );

    let (status, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK, "{exam}");
    let sections = &exam["sections"];
    assert_eq!(sections[0]["stimulus"]["kind"], "image_set");
    assert_eq!(sections[0]["items"][0]["item"]["correct"], "B");
    assert_eq!(sections[1]["stimulus"]["options"][1]["text"], "Ben");
    assert_eq!(sections[2]["skill"], "listening");
    assert_eq!(
        (&sections[2]["paper"], &sections[3]["paper"]),
        (&json!("listening"), &json!("reading_writing"))
    );
    assert_eq!(
        sections[2]["items"][0]["item"]["accepted"],
        json!(["Tuesday"])
    );
    assert_eq!(sections[3]["items"][0]["item"]["item_type"], "open_writing");
    app.stop().await
}

#[tokio::test]
async fn every_item_type_reaches_the_preview_read_for_the_level() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let (status, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK, "{exam}");
    let sections = &exam["sections"];
    assert_eq!(sections[4]["reported_skill"], "use_of_english");
    assert_eq!(sections[0]["reported_skill"], json!(null));
    // Read for the A2 level: B2's word limits, the sentence split at the gap.
    let kwt = &sections[4]["items"][0]["item"];
    assert_eq!(
        (&kwt["min_words"], &kwt["max_words"]),
        (&json!(2), &json!(5))
    );
    assert_eq!(
        (&kwt["before_gap"], &kwt["after_gap"]),
        (&json!("I think "), &json!(" plan."))
    );
    assert_eq!(sections[5]["stimulus"]["audio"]["asset_id"], "part4.mp3");
    let types: Vec<&str> = (sections.as_array().into_iter().flatten())
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .filter_map(|item| item["item"]["item_type"].as_str())
        .collect();
    for expected in [
        "single_choice",
        "matching",
        "gap_fill",
        "open_writing",
        "key_word_transformation",
        "colour_task",
        "mark_toggle",
        "drawing",
    ] {
        assert!(
            types.contains(&expected),
            "{expected} missing from {types:?}"
        );
    }
    app.stop().await
}

#[tokio::test]
async fn exam_files_are_served_with_ranges_for_seeking() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let uri = format!("/api/exams/{id}/assets/talk.mp3");

    let (status, body) = get_bytes(&app, &uri, &teacher, None).await?;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, RECORDING));
    let (status, body) = get_bytes(&app, &uri, &teacher, Some("bytes=4-9")).await?;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::PARTIAL_CONTENT, &RECORDING[4..=9])
    );

    let missing = format!("/api/exams/{id}/assets/other.mp3");
    let (status, _) = get_bytes(&app, &missing, &teacher, None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn a_teacher_publishes_a_draft_once() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let publish = format!("/api/exams/{id}/publish");

    let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, _) = app
        .call("POST", "/api/exams/999/publish", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(exams[0]["status"], "published");
    let approver = sqlx::query_scalar!(
        "SELECT published_by FROM exam_versions WHERE exam_id = $1 AND state = 'published'",
        id
    )
    .fetch_one(app.database.pool())
    .await?;
    assert_eq!(approver, Some(app.teacher_id));
    app.stop().await
}

#[tokio::test]
async fn the_year_and_the_minutes_come_from_the_file() -> Result<(), db::Error> {
    let app = App::start().await?;
    let mut exam = exam_file();
    exam["title"] = json!("Made-up A2 test 2019");
    exam["duration_minutes"] = json!(90);
    let file = write_exam(&app, &exam, true)?;
    import_exam(app.database.pool(), &file, &app.assets_dir).await?;
    let teacher = app.login("teacher").await?;
    let (_, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(exams[0]["year"], 2019);
    // 90 minutes split as the official 60 and 35.
    assert_eq!(
        exams[0]["papers"],
        json!([{ "paper": "reading_writing", "minutes": 57 },
               { "paper": "listening", "minutes": 33 }])
    );
    app.stop().await
}

#[tokio::test]
async fn a_teacher_sets_the_minutes_of_every_paper() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    let uri = format!("/api/exams/{id}/papers");
    let minutes = json!([{ "paper": "listening", "minutes": 40 },
                         { "paper": "reading_writing", "minutes": 70 }]);

    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(minutes)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(
        exam["papers"],
        json!([{ "paper": "reading_writing", "minutes": 70 },
               { "paper": "listening", "minutes": 40 }])
    );

    for wrong in [
        json!([{ "paper": "listening", "minutes": 40 }]),
        json!([{ "paper": "listening", "minutes": 40 }, { "paper": "reading_writing", "minutes": 0 }]),
        json!([{ "paper": "listening", "minutes": 40 }, { "paper": "writing", "minutes": 40 }]),
    ] {
        let (status, _, _) = app
            .call("PUT", &uri, Some(&teacher), Some(wrong.clone()))
            .await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{wrong}");
    }
    let (status, _, _) = app
        .call(
            "PUT",
            "/api/exams/999/papers",
            Some(&teacher),
            Some(json!([])),
        )
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn an_unpublished_exam_is_retired_until_published_again() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    app.call(
        "POST",
        &format!("/api/exams/{id}/publish"),
        Some(&teacher),
        None,
    )
    .await?;

    let unpublish = format!("/api/exams/{id}/unpublish");
    for _ in 0..2 {
        let (status, _, _) = app.call("POST", &unpublish, Some(&teacher), None).await?;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let (_, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(
        (&exam["status"], &exam["state"], &exam["version"]),
        (&json!("draft"), &json!("retired"), &json!(1))
    );
    // Publishing again brings the same version back: it was approved.
    let (status, _, _) = app
        .call(
            "POST",
            &format!("/api/exams/{id}/publish"),
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, exam, _) = app
        .call("GET", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(
        (&exam["state"], &exam["version"]),
        (&json!("published"), &json!(1))
    );
    let (status, _, _) = app
        .call("POST", "/api/exams/999/unpublish", Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn an_exam_in_an_open_lesson_stays() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let teacher = app.login("teacher").await?;
    app.call(
        "POST",
        &format!("/api/exams/{id}/publish"),
        Some(&teacher),
        None,
    )
    .await?;
    let lesson = json!({ "exam_id": id, "student_ids": [app.student_id],
                         "control": "teacher", "answer_mode": "shared" });
    let (status, _, _) = app
        .call("POST", "/api/lessons", Some(&teacher), Some(lesson))
        .await?;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _, _) = app
        .call(
            "POST",
            &format!("/api/exams/{id}/unpublish"),
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, _) = app
        .call("DELETE", &format!("/api/exams/{id}"), Some(&teacher), None)
        .await?;
    assert_eq!(status, StatusCode::CONFLICT);
    app.stop().await
}

#[tokio::test]
async fn an_exam_is_deleted_with_its_files_until_a_student_answers() -> Result<(), db::Error> {
    let app = App::start().await?;
    let pool = app.database.pool();
    let answered = import(&app).await?;
    let teacher = app.login("teacher").await?;
    sqlx::query!(
        "INSERT INTO answer_events (student_id, exam_item_id, mode, answer, correct, total_ms)
         SELECT $1, i.id, 'lesson', 'B', true, 1000
         FROM exam_items i JOIN exam_sections s ON s.id = i.section_id JOIN exam_versions v ON v.id = s.version_id
         WHERE v.exam_id = $2 LIMIT 1",
        app.student_id,
        answered
    )
    .execute(pool)
    .await?;
    let (_, exams, _) = app.call("GET", "/api/exams", Some(&teacher), None).await?;
    assert_eq!(exams[0]["answered"], true);
    let (status, _, _) = app
        .call(
            "DELETE",
            &format!("/api/exams/{answered}"),
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::CONFLICT);

    let mut other = exam_file();
    other["id"] = json!("made-up-a2-copy");
    let file = write_exam(&app, &other, true)?;
    let unused = import_exam(pool, &file, &app.assets_dir).await?.id;
    assert_eq!(copied_files(&app.assets_dir)?, 8);
    let (status, _, _) = app
        .call(
            "DELETE",
            &format!("/api/exams/{unused}"),
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(copied_files(&app.assets_dir)?, 4);
    let (status, _, _) = app
        .call(
            "DELETE",
            &format!("/api/exams/{unused}"),
            Some(&teacher),
            None,
        )
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn students_and_strangers_cannot_reach_exams() -> Result<(), db::Error> {
    let app = App::start().await?;
    let id = import(&app).await?;
    let student = app.login("student").await?;
    let uris = [
        ("GET", "/api/exams".to_owned()),
        ("GET", format!("/api/exams/{id}")),
        ("GET", format!("/api/exams/{id}/assets/sign.png")),
        ("POST", format!("/api/exams/{id}/publish")),
        ("POST", format!("/api/exams/{id}/unpublish")),
        ("PUT", format!("/api/exams/{id}/papers")),
        ("DELETE", format!("/api/exams/{id}")),
    ];
    for (method, uri) in &uris {
        // A body the route reads, so the refusal is about who asks.
        let body = (*method == "PUT").then(|| json!([]));
        let (status, _, _) = app.call(method, uri, Some(&student), body.clone()).await?;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        let (status, _, _) = app.call(method, uri, None, body).await?;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    app.stop().await
}

#[tokio::test]
async fn a_broken_import_stores_nothing() -> Result<(), db::Error> {
    let app = App::start().await?;
    let pool = app.database.pool();

    let file = write_exam(&app, &exam_file(), false)?;
    let refused = import_exam(pool, &file, &app.assets_dir).await;
    assert!(
        matches!(&refused, Err(ImportError::Invalid(reason)) if reason.contains("talk.mp3")),
        "{refused:?}"
    );
    let exams = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM exams"#)
        .fetch_one(pool)
        .await?;
    assert_eq!(exams, 0);
    assert_eq!(copied_files(&app.assets_dir)?, 0);

    import(&app).await?;
    let again = import_exam(
        pool,
        &app.assets_dir.join("source/exam.json"),
        &app.assets_dir,
    )
    .await;
    assert!(
        matches!(&again, Err(ImportError::AlreadyImported(id)) if id == "made-up-a2"),
        "{again:?}"
    );
    assert_eq!(copied_files(&app.assets_dir)?, 4);
    app.stop().await
}

/// Number of files directly in the assets directory (copies of imports).
fn copied_files(dir: &Path) -> Result<usize, db::Error> {
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        if entry?.file_type()?.is_file() {
            count += 1;
        }
    }
    Ok(count)
}
