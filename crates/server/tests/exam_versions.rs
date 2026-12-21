//! Integration tests of exam versions and the editor's routes: a draft is
//! changed one field at a time and keeps what the server does not know, a
//! published exam edited becomes a new draft version while the answers
//! point to the old one, a draft with problems is not published, a draft
//! is thrown away, and an exam is copied as a new one with its own files.

mod common;
mod exam_fixture;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::App;
use exam_fixture::import;
use serde_json::{Value, json};
use server::{
    db,
    exams::{Which, load_exam},
};

/// The made-up exam imported, and a logged-in teacher's session cookie.
struct Bank {
    app: App,
    cookie: String,
    /// Id of the made-up exam.
    id: i64,
}

impl Bank {
    /// Starts the app, imports the made-up exam and logs the teacher in.
    async fn start() -> Result<Self, db::Error> {
        let app = App::start().await?;
        let id = import(&app).await?;
        let cookie = app.login("teacher").await?;
        Ok(Self { app, cookie, id })
    }

    /// Calls `path` under the exam's URL (`/api/exams/{id}` + `path`) as the
    /// teacher; status and JSON body.
    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<(StatusCode, Value), db::Error> {
        let uri = format!("/api/exams/{}{path}", self.id);
        let (status, json, _) = self
            .app
            .call(method, &uri, Some(&self.cookie), body)
            .await?;
        Ok((status, json))
    }

    /// The status of [`Bank::call`].
    async fn status(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<StatusCode, db::Error> {
        Ok(self.call(method, path, body).await?.0)
    }

    /// The current version of the exam, as the preview and the editor get it.
    async fn current(&self) -> Result<Value, db::Error> {
        let (status, exam) = self.call("GET", "", None).await?;
        assert_eq!(status, StatusCode::OK, "{exam}");
        Ok(exam)
    }
}

/// Id of item `item` of section `section` of `exam`.
fn item_id(exam: &Value, section: usize, item: usize) -> i64 {
    exam["sections"][section]["items"][item]["id"]
        .as_i64()
        .unwrap_or_default()
}

/// Id of section `section` of `exam`.
fn section_id(exam: &Value, section: usize) -> i64 {
    exam["sections"][section]["id"].as_i64().unwrap_or_default()
}

/// A single-choice item with the answer key `correct`.
fn choice(correct: &str) -> Value {
    json!({
        "item_type": "single_choice", "prompt": "What does the sign say now?",
        "options": [{ "kind": "text", "key": "A", "text": "Open" },
                    { "kind": "text", "key": "B", "text": "Closed" }],
        "correct": correct, "shuffle_options": false, "points": 1 })
}

/// A reading section titled `title` over `stimulus`.
fn section(title: &str, stimulus: &Value) -> Value {
    json!({ "title": title, "skill": "reading", "reported_skill": null, "stimulus": stimulus })
}

#[tokio::test]
async fn the_title_level_and_year_are_saved() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let (status, draft) = bank.call("POST", "/draft", None).await?;
    assert_eq!(status, StatusCode::OK, "{draft}");
    assert_eq!(
        (&draft["version"], &draft["state"]),
        (&json!(1), &json!("draft"))
    );
    let meta = json!({ "title": "Renamed", "level": "A2_KEY", "year": 2021 });
    let status = bank.status("PUT", "/draft", Some(meta)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for (title, year) in [(" ", json!(null)), ("T", json!(1800))] {
        let meta = json!({ "title": title, "level": "A2_KEY", "year": year });
        let status = bank.status("PUT", "/draft", Some(meta)).await?;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{title} {year}");
    }
    let exam = bank.current().await?;
    assert_eq!(
        (&exam["title"], &exam["year"], &exam["version"]),
        (&json!("Renamed"), &json!(2021), &json!(1))
    );
    bank.app.stop().await
}

#[tokio::test]
async fn an_item_and_a_stimulus_keep_what_the_server_does_not_know() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let draft = bank.current().await?;
    let (item, listening) = (item_id(&draft, 0, 0), section_id(&draft, 2));
    let status = bank
        .status("PUT", &format!("/draft/items/{item}"), Some(choice("A")))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let recording = json!({ "kind": "audio_asset", "asset_id": "talk.mp3" });
    let changed = Some(section("Listening One", &recording));
    let path = format!("/draft/sections/{listening}");
    assert_eq!(
        bank.status("PUT", &path, changed).await?,
        StatusCode::NO_CONTENT
    );

    let exam = bank.current().await?;
    assert_eq!(exam["sections"][0]["items"][0]["item"]["correct"], "A");
    assert_eq!(exam["sections"][2]["title"], "Listening One");
    // The item's id in the file and the recording's replay limit stay.
    let stored = sqlx::query!(
        r#"SELECT i.content AS item, s.stimulus FROM exam_items i, exam_sections s
           WHERE i.id = $1 AND s.id = $2"#,
        item,
        listening
    )
    .fetch_one(bank.app.database.pool())
    .await?;
    assert_eq!(
        (&stored.item["id"], &stored.stimulus["plays"]),
        (&json!("q1"), &json!(1))
    );
    bank.app.stop().await
}

#[tokio::test]
async fn items_change_order_only_where_the_stimulus_allows() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let draft = bank.current().await?;
    let empty = Some(section(
        "Extra",
        &json!({ "kind": "passage_text", "text": "" }),
    ));
    let (status, added) = bank.call("POST", "/draft/sections", empty).await?;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    let extra = added["id"].as_i64().unwrap_or_default();
    let mut items = Vec::new();
    for correct in ["A", "B"] {
        let path = format!("/draft/sections/{extra}/items");
        let (status, item) = bank.call("POST", &path, Some(choice(correct))).await?;
        assert_eq!(status, StatusCode::CREATED);
        items.push(item["id"].as_i64().unwrap_or_default());
    }
    let order = format!("/draft/sections/{extra}/order");
    let reversed = Some(json!([items[1], items[0]]));
    assert_eq!(
        bank.status("PUT", &order, reversed).await?,
        StatusCode::NO_CONTENT
    );
    let short = Some(json!([items[1]]));
    let status = bank.status("PUT", &order, short).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // A passage numbers its items in its own order.
    let bound = format!("/draft/sections/{}/order", section_id(&draft, 4));
    let pair = Some(json!([item_id(&draft, 4, 1), item_id(&draft, 4, 0)]));
    assert_eq!(
        bank.status("PUT", &bound, pair).await?,
        StatusCode::CONFLICT
    );

    let exam = bank.current().await?;
    assert_eq!(
        (
            &exam["sections"][8]["fixed_order"],
            &exam["sections"][4]["fixed_order"]
        ),
        (&json!(false), &json!(true))
    );
    assert_eq!(item_id(&exam, 8, 0), items[1]);
    assert_eq!(exam["sections"][8]["items"][1]["item"]["correct"], "A");
    bank.app.stop().await
}

#[tokio::test]
async fn sections_are_reordered_and_removed_with_their_items() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let draft = bank.current().await?;
    let mut order: Vec<i64> = (0..8).map(|index| section_id(&draft, index)).collect();
    order.rotate_right(1);
    let status = bank
        .status("PUT", "/draft/order", Some(json!(order)))
        .await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let deleted = format!("/draft/sections/{}", section_id(&draft, 6));
    assert_eq!(
        bank.status("DELETE", &deleted, None).await?,
        StatusCode::NO_CONTENT
    );
    let deleted = format!("/draft/items/{}", item_id(&draft, 0, 0));
    assert_eq!(
        bank.status("DELETE", &deleted, None).await?,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bank.status("DELETE", &deleted, None).await?,
        StatusCode::NOT_FOUND
    );

    let exam = bank.current().await?;
    let titles: Vec<&str> = (exam["sections"].as_array().into_iter().flatten())
        .filter_map(|section| section["title"].as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Reasoning",
            "Reading Part 1",
            "Reading Part 2",
            "Listening Part 1",
            "Writing Part 1",
            "Reading Part 5",
            "Listening Part 4"
        ]
    );
    assert_eq!(exam["sections"][1]["items"], json!([]));
    bank.app.stop().await
}

#[tokio::test]
async fn a_draft_with_problems_is_not_published() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let draft = bank.current().await?;
    let (first, item) = (section_id(&draft, 0), item_id(&draft, 0, 0));
    let item_path = format!("/draft/items/{item}");
    let section_path = format!("/draft/sections/{first}");
    // Saved half-finished, not lost: a key that names no option.
    let status = bank.status("PUT", &item_path, Some(choice("C"))).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let missing = json!({ "kind": "image_set", "asset_ids": ["nowhere.png"] });
    bank.status("PUT", &section_path, Some(section("Pictures", &missing)))
        .await?;

    let (status, problems) = bank.call("POST", "/publish", None).await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        problems,
        json!([{ "section": first, "item": null,
                 "reason": "nowhere.png is not a file of this exam" },
               { "section": first, "item": item,
                 "reason": "the answer key C names no option" }])
    );
    assert_eq!(bank.current().await?["problems"], problems);

    bank.status("PUT", &item_path, Some(choice("B"))).await?;
    let sign = json!({ "kind": "image_set", "asset_ids": ["sign.png"] });
    bank.status("PUT", &section_path, Some(section("Pictures", &sign)))
        .await?;
    assert_eq!(
        bank.status("POST", "/publish", None).await?,
        StatusCode::NO_CONTENT
    );
    bank.app.stop().await
}

/// Records a right answer of `student` to exam item `item`.
async fn answer(app: &App, student: i64, item: i64) -> Result<(), db::Error> {
    sqlx::query!(
        "INSERT INTO answer_events (student_id, exam_item_id, mode, answer, correct, total_ms)
         VALUES ($1, $2, 'lesson', 'B', true, 1000)",
        student,
        item
    )
    .execute(app.database.pool())
    .await?;
    Ok(())
}

/// The number of the published version of exam `id`.
async fn published_version(app: &App, id: i64) -> Result<i32, db::Error> {
    let mut connection = app.database.pool().acquire().await?;
    let live = load_exam(&mut connection, id, Which::Published).await?;
    Ok(live.ok_or("no published version")?.version)
}

#[tokio::test]
async fn an_edited_published_exam_is_a_new_version() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    bank.status("POST", "/publish", None).await?;
    let answered = item_id(&bank.current().await?, 0, 0);
    answer(&bank.app, bank.app.student_id, answered).await?;
    // Nothing changes in place: there is no draft yet.
    let old_item = format!("/draft/items/{answered}");
    let status = bank.status("PUT", &old_item, Some(choice("A"))).await?;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, draft) = bank.call("POST", "/draft", None).await?;
    assert_eq!(
        (&draft["version"], &draft["state"], &draft["status"]),
        (&json!(2), &json!("draft"), &json!("published"))
    );
    assert_ne!(item_id(&draft, 0, 0), answered);
    let status = bank.status("PUT", &old_item, Some(choice("A"))).await?;
    assert_eq!(status, StatusCode::NOT_FOUND, "version 1 is not the draft");
    let new_item = format!("/draft/items/{}", item_id(&draft, 0, 0));
    bank.status("PUT", &new_item, Some(choice("A"))).await?;

    // Students get version 1 until the draft is published.
    assert_eq!(published_version(&bank.app, bank.id).await?, 1);
    assert_eq!(
        bank.status("POST", "/publish", None).await?,
        StatusCode::NO_CONTENT
    );
    assert_eq!(published_version(&bank.app, bank.id).await?, 2);
    bank.app.stop().await
}

#[tokio::test]
async fn answers_keep_pointing_to_the_version_they_answered() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    bank.status("POST", "/publish", None).await?;
    let answered = item_id(&bank.current().await?, 0, 0);
    answer(&bank.app, bank.app.student_id, answered).await?;
    let (_, draft) = bank.call("POST", "/draft", None).await?;
    let new_item = format!("/draft/items/{}", item_id(&draft, 0, 0));
    bank.status("PUT", &new_item, Some(choice("A"))).await?;
    bank.status("POST", "/publish", None).await?;

    let old = sqlx::query!(
        r#"SELECT v.number, v.state, i.content->>'correct' AS "correct!"
           FROM answer_events a JOIN exam_items i ON i.id = a.exam_item_id
           JOIN exam_sections s ON s.id = i.section_id JOIN exam_versions v ON v.id = s.version_id
           WHERE a.student_id = $1"#,
        bank.app.student_id
    )
    .fetch_one(bank.app.database.pool())
    .await?;
    assert_eq!(
        (old.number, old.state.as_str(), old.correct.as_str()),
        (1, "retired", "B")
    );
    let (_, exams, _) = bank
        .app
        .call("GET", "/api/exams", Some(&bank.cookie), None)
        .await?;
    assert_eq!(exams[0]["answered"], true);
    // An exam answered in any version is never deleted.
    assert_eq!(bank.status("DELETE", "", None).await?, StatusCode::CONFLICT);
    bank.app.stop().await
}

#[tokio::test]
async fn an_exam_is_copied_as_a_new_draft_with_its_own_files() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let (status, copy) = bank.call("POST", "/copy", None).await?;
    assert_eq!(status, StatusCode::CREATED, "{copy}");
    let (_, second) = bank.call("POST", "/copy", None).await?;
    assert_ne!(second["id"], copy["id"]);
    let ids = sqlx::query_scalar!("SELECT source_id FROM exams ORDER BY id")
        .fetch_all(bank.app.database.pool())
        .await?;
    assert_eq!(ids, ["made-up-a2", "made-up-a2-copy", "made-up-a2-copy-2"]);

    let copy_id = copy["id"].as_i64().unwrap_or_default();
    let uri = format!("/api/exams/{copy_id}");
    let (_, exam, _) = bank.app.call("GET", &uri, Some(&bank.cookie), None).await?;
    assert_eq!(
        (&exam["title"], &exam["state"]),
        (&json!("Made-up A2 test (copy)"), &json!("draft"))
    );
    assert_eq!(exam["sections"].as_array().map(Vec::len), Some(8));
    // Deleting the original leaves the copy's files.
    assert_eq!(
        bank.status("DELETE", "", None).await?,
        StatusCode::NO_CONTENT
    );
    let file = Request::get(format!("{uri}/assets/talk.mp3"))
        .header(header::COOKIE, &bank.cookie)
        .body(Body::empty())?;
    assert_eq!(bank.app.send(file).await?.status(), StatusCode::OK);
    bank.app.stop().await
}

#[tokio::test]
async fn edits_need_a_teacher_and_a_draft() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let student = bank.app.login("student").await?;
    let meta = json!({ "title": "T", "level": "A2_KEY", "year": null });
    let uri = format!("/api/exams/{}/draft", bank.id);
    let (status, _, _) = (bank.app)
        .call("PUT", &uri, Some(&student), Some(meta.clone()))
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    for (method, uri) in [
        ("POST", "/api/exams/999/draft"),
        ("POST", "/api/exams/999/copy"),
        ("PUT", "/api/exams/999/draft"),
    ] {
        let (status, _, _) = (bank.app)
            .call(method, uri, Some(&bank.cookie), Some(meta.clone()))
            .await?;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
    // A published exam has no draft until one is started.
    bank.status("POST", "/publish", None).await?;
    let status = bank.status("DELETE", "/draft/items/1", None).await?;
    assert_eq!(status, StatusCode::CONFLICT);
    bank.app.stop().await
}

#[tokio::test]
async fn a_discarded_draft_brings_the_published_version_back() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    // The imported draft is the only version: delete the exam instead.
    assert_eq!(
        bank.status("DELETE", "/draft", None).await?,
        StatusCode::CONFLICT
    );
    assert_eq!(
        bank.status("POST", "/publish", None).await?,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bank.status("DELETE", "/draft", None).await?,
        StatusCode::CONFLICT
    );
    assert_eq!(bank.status("POST", "/draft", None).await?, StatusCode::OK);
    let meta = json!({ "title": "Spoilt", "level": "A2_KEY", "year": null });
    assert_eq!(
        bank.status("PUT", "/draft", Some(meta)).await?,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        bank.status("DELETE", "/draft", None).await?,
        StatusCode::NO_CONTENT
    );
    let exam = bank.current().await?;
    assert_eq!(
        (&exam["version"], &exam["state"], &exam["title"]),
        (&json!(1), &json!("published"), &json!("Made-up A2 test"))
    );
    // The next draft takes the free number again.
    let (_, draft) = bank.call("POST", "/draft", None).await?;
    assert_eq!(draft["version"], 2);
    bank.app.stop().await
}

#[tokio::test]
async fn copies_made_at_once_get_their_own_ids() -> Result<(), db::Error> {
    let bank = Bank::start().await?;
    let copies = (0..6).map(|_| bank.call("POST", "/copy", None));
    let mut ids = Vec::new();
    for copy in futures_util::future::join_all(copies).await {
        let (status, created) = copy?;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        ids.push(created["id"].as_i64().unwrap_or_default());
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 6);
    bank.app.stop().await
}
