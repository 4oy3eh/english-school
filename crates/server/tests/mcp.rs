//! Integration tests of the MCP server (`docs/MCP.md`, steps 1 and 2; the
//! changes of step 3 are in `mcp_changes.rs`, the colouring of step 6 in
//! `mcp_colouring.rs`): who
//! may call `/mcp`, the tools it lists, each tool's answer on the made-up
//! exam, and the AI jobs taken and finished through it, sent as Claude Code
//! sends them (JSON-RPC over HTTP POST).

mod assignment_fixture;
mod attempt_fixture;
mod common;
mod exam_fixture;
mod mcp_client;

use std::net::SocketAddr;

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use common::{App, WORKER_TOKEN};
use mcp_client::{ANSWERS, LOOPBACK, call, handed_in, marks, post, refused, tool};
use serde_json::{Value, json};
use server::{
    ai::jobs::{self, LEASE_RAN_OUT},
    db,
};

/// Every tool, by name.
const TOOLS: [&str; 30] = [
    "ai_job_picture",
    "apply_changes",
    "behaviour_timeline",
    "check_changes",
    "colouring_work",
    "compose_exam_draft",
    "edit_exam_draft",
    "fail_ai_job",
    "find_exam_parts",
    "finish_ai_job",
    "flag_student",
    "import_exam_draft",
    "import_listening_clues",
    "inbox",
    "integrity_flags",
    "key_mismatches",
    "lesson_status",
    "list_students",
    "list_tests",
    "next_ai_job",
    "pipeline_status",
    "propose_explanation",
    "propose_key_answer",
    "student_report_data",
    "student_tests",
    "student_work",
    "test_results",
    "test_status",
    "undo_action",
    "withdraw_flag",
];

#[tokio::test]
async fn only_this_pc_with_the_worker_token() -> Result<(), db::Error> {
    let app = App::start().await?;
    let list = |peer, token| post(&app, peer, token, "tools/list", json!({}));
    let token = Some(WORKER_TOKEN);
    assert_eq!(
        list(Some("192.168.1.20:50000"), token).await?.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(list(None, token).await?.0, StatusCode::FORBIDDEN);
    assert_eq!(
        list(Some(LOOPBACK), None).await?.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        list(Some(LOOPBACK), Some("guess")).await?.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(list(Some(LOOPBACK), token).await?.0, StatusCode::OK);
    // Through a reverse proxy on the same machine: the client it names is
    // not this PC.
    let mut request = Request::post("/mcp")
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::AUTHORIZATION, format!("Bearer {WORKER_TOKEN}"))
        .header("x-forwarded-for", "203.0.113.5")
        .body(Body::empty())?;
    request
        .extensions_mut()
        .insert(ConnectInfo(LOOPBACK.parse::<SocketAddr>()?));
    assert_eq!(app.send(request).await?.status(), StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn a_page_in_a_browser_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
    let mut request = Request::post("/mcp")
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::ORIGIN, "http://evil.example")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::AUTHORIZATION, format!("Bearer {WORKER_TOKEN}"))
        .body(Body::from(body.to_string()))?;
    request
        .extensions_mut()
        .insert(ConnectInfo(LOOPBACK.parse::<SocketAddr>()?));
    assert_eq!(app.send(request).await?.status(), StatusCode::FORBIDDEN);
    app.stop().await
}

#[tokio::test]
async fn lists_the_tools_read_only_but_the_ai_jobs_changes_flags_and_drafts()
-> Result<(), db::Error> {
    let app = App::start().await?;
    let listed = call(&app, "tools/list", json!({})).await?;
    let tools = listed["tools"].as_array().ok_or("no tools")?;
    let mut names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, TOOLS);
    for tool in tools {
        let name = tool["name"].as_str().unwrap_or_default();
        let writes = name.ends_with("_ai_job")
            || [
                "apply_changes",
                "undo_action",
                "flag_student",
                "withdraw_flag",
                "propose_key_answer",
                "import_exam_draft",
                "import_listening_clues",
                "edit_exam_draft",
                "compose_exam_draft",
                "propose_explanation",
            ]
            .contains(&name);
        assert_eq!(tool["annotations"]["readOnlyHint"], !writes, "{tool}");
        if writes {
            // An undo deletes what a batch added, such as a new student.
            let destroys = name == "undo_action";
            assert_eq!(tool["annotations"]["destructiveHint"], destroys, "{tool}");
        }
        // An answer with a picture has no structured part (Claude Code
        // drops the image beside one), so no output schema.
        if !["ai_job_picture", "colouring_work"].contains(&name) {
            assert_eq!(tool["outputSchema"]["type"], "object", "{tool}");
        }
        assert!(
            tool["description"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
    }
    app.stop().await
}

#[tokio::test]
async fn a_handed_in_test_in_every_tool() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let test = started.test_id;
    let link = format!(
        "http://127.0.0.1:8080/teacher/tests/{test}/results/{}",
        app.student_id
    );

    let open = tool(&app, "list_tests", json!({})).await?;
    assert_eq!(open["tests"][0]["test_id"], test);
    assert_eq!(open["tests"][0]["status"], "open");
    assert_eq!(open["tests"][0]["handed_in"], 1);
    let closed = tool(&app, "list_tests", json!({ "state": "closed" })).await?;
    assert_eq!(closed["tests"], json!([]));

    let status = tool(&app, "test_status", json!({ "test_id": test })).await?;
    let row = &status["students"][0];
    assert_eq!(
        row["time"],
        json!({ "state": "finished", "ending": "submitted" })
    );
    assert!(row["handed_in_at"].is_string());
    assert_eq!(row["link"], link.as_str());
    let since = json!({ "test_id": test, "handed_in_since_minutes": 60 });
    assert_eq!(
        tool(&app, "test_status", since).await?["students"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );

    let results = tool(&app, "test_results", json!({ "test_id": test })).await?;
    let row = &results["students"][0];
    assert_eq!(row["state"], "waiting");
    assert_eq!(row["total"], json!({ "awarded": 3.0, "max": 32.0 }));
    assert_eq!(row["link"], link.as_str());

    // The Writing waits for an AI: the work is handed in, not checked.
    let pipeline = tool(&app, "pipeline_status", json!({ "test_id": test })).await?;
    let row = &pipeline["students"][0];
    assert_eq!(row["stage"], "waiting_for_marks");
    assert_eq!(row["writing"][0]["ai"], "queued");
    assert_eq!(row["next"], "wait_ai");
    let inbox = tool(&app, "inbox", json!({})).await?;
    assert_eq!(inbox["tests"][0]["test_id"], test);
    assert_eq!(inbox["tests"][0]["students"][0]["next"], "wait_ai");
    app.stop().await
}

#[tokio::test]
async fn a_students_text_comes_fenced() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let arguments = json!({ "test_id": started.test_id, "student_id": app.student_id });
    let work = tool(&app, "student_work", arguments).await?;
    let fence = work["fence"].as_str().ok_or("no fence")?;
    assert_eq!(fence.len(), 12);
    let tag = |text: &str| format!("<student-text-{fence}>{text}</student-text-{fence}>");
    let answer_to = |question: &str| {
        (work["questions"].as_array().into_iter().flatten())
            .find(|row| {
                row["question"]
                    .as_str()
                    .is_some_and(|q| q.starts_with(question))
            })
            .map(|row| row["answer"].clone())
    };
    // A choice by its option's words, not the student's text.
    assert_eq!(answer_to("What does the sign say?"), Some(json!("Closed")));
    assert_eq!(
        answer_to("There is a lot of"),
        Some(json!(tag("competing")))
    );
    assert_eq!(work["writing"][0]["text"], tag(ANSWERS[2].1).as_str());
    assert_eq!(work["marked"], true);
    app.stop().await
}

#[tokio::test]
async fn students_by_name_group_and_classmates() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let other = sqlx::query_scalar!("SELECT id FROM users WHERE username = 'other'")
        .fetch_one(app.database.pool())
        .await?;
    let group = json!({ "name": "Group 1", "level": "A2_KEY",
                        "student_ids": [app.student_id, other] });
    let (status, created, _) = app
        .call("POST", "/api/groups", Some(&started.teacher), Some(group))
        .await?;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let found = tool(
        &app,
        "list_students",
        json!({ "classmates_of": app.student_id }),
    )
    .await?;
    assert_eq!(
        found["students"],
        json!([{ "student_id": other, "username": "other",
                                           "groups": ["Group 1"] }])
    );
    assert_eq!(found["groups"][0]["students"], 2);
    let by_name = tool(&app, "list_students", json!({ "name": "STU" })).await?;
    assert_eq!(by_name["students"][0]["username"], "student");

    // "t" is in both names: candidates to choose from, no tests yet.
    let both = tool(&app, "student_tests", json!({ "student": "t" })).await?;
    assert_eq!(both["candidates"].as_array().map(Vec::len), Some(2));
    assert_eq!(both["tests"], json!([]));
    let one = tool(&app, "student_tests", json!({ "student": app.student_id })).await?;
    assert_eq!(one["tests"][0]["test_id"], started.test_id);
    assert_eq!(one["tests"][0]["state"], "waiting");

    let group_id = created["id"].as_i64().ok_or("no group id")?;
    let of_group = json!({ "test_id": started.test_id, "group_id": group_id });
    let results = tool(&app, "test_results", of_group).await?;
    assert_eq!(results["students"].as_array().map(Vec::len), Some(1));
    app.stop().await
}

#[tokio::test]
async fn a_wrong_input_says_what_to_change() -> Result<(), db::Error> {
    let app = App::start().await?;
    let started = handed_in(&app).await?;
    let no_test = refused(&app, "test_results", json!({ "test_id": 999 })).await?;
    assert!(no_test.contains("list_tests"), "{no_test}");
    let other = sqlx::query_scalar!("SELECT id FROM users WHERE username = 'other'")
        .fetch_one(app.database.pool())
        .await?;
    let not_started = json!({ "test_id": started.test_id, "student_id": other });
    let message = refused(&app, "student_work", not_started).await?;
    assert!(message.contains("has not started"), "{message}");
    let since = json!({ "test_id": started.test_id, "handed_in_since_minutes": 0 });
    assert!(refused(&app, "test_status", since).await?.contains("1 to"));
    assert!(
        refused(&app, "lesson_status", json!({ "lesson_id": 5 }))
            .await?
            .contains("no lesson")
    );
    app.stop().await
}

#[tokio::test]
async fn an_open_lesson_and_its_students() -> Result<(), db::Error> {
    let app = App::start().await?;
    let teacher = app.login("teacher").await?;
    let exam_id = assignment_fixture::published_exam(&app, &teacher).await?;
    let body = json!({ "exam_id": exam_id, "student_ids": [app.student_id],
                       "control": "teacher", "answer_mode": "shared" });
    let (status, opened, _) = app
        .call("POST", "/api/lessons", Some(&teacher), Some(body))
        .await?;
    assert_eq!(status, StatusCode::CREATED, "{opened}");

    let lessons = tool(&app, "lesson_status", json!({})).await?;
    let lesson = &lessons["lessons"][0];
    assert_eq!(lesson["lesson_id"], opened["id"]);
    assert_eq!(lesson["mode"], "together");
    assert_eq!(
        lesson["students"],
        json!([{ "student_id": app.student_id,
        "username": "student", "online": false, "answered": 0 }])
    );
    let inbox = tool(&app, "inbox", json!({})).await?;
    assert_eq!(inbox["lessons"][0]["lesson_id"], opened["id"]);
    app.stop().await
}

/// The provider, model id and outcome of each call of job `id`, in order.
async fn calls_of(
    app: &App,
    id: &Value,
) -> Result<Vec<(String, Option<String>, String)>, db::Error> {
    Ok(sqlx::query_as(
        "SELECT provider, model_id, outcome FROM ai_calls WHERE job_id = $1 ORDER BY id",
    )
    .bind(id.as_i64().ok_or("no job id")?)
    .fetch_all(app.database.pool())
    .await?)
}

#[tokio::test]
async fn claude_code_marks_a_writing_through_the_job_tools() -> Result<(), db::Error> {
    let app = App::start().await?;
    assert_eq!(
        tool(&app, "next_ai_job", json!({})).await?["job"],
        Value::Null
    );
    let started = handed_in(&app).await?;

    let job = tool(&app, "next_ai_job", json!({})).await?["job"].clone();
    assert_eq!(job["kind"], "writing.grade");
    assert_eq!(job["lease_seconds"], 900);
    let id = job["job_id"].clone();
    let send =
        |result: Value, model: &str| json!({ "job_id": id, "result": result, "model_id": model });

    let no_model = refused(&app, "finish_ai_job", send(marks(3), " ")).await?;
    assert!(no_model.contains("model_id"), "{no_model}");
    let wrong_shape = refused(&app, "finish_ai_job", send(json!({}), "claude-opus-5-5")).await?;
    assert!(
        wrong_shape.contains("You still hold the job"),
        "{wrong_shape}"
    );
    let done = tool(&app, "finish_ai_job", send(marks(3), "claude-opus-5-5")).await?;
    assert_eq!(done["job_id"], id);
    let again = refused(&app, "finish_ai_job", send(marks(3), "claude-opus-5-5")).await?;
    assert!(again.contains("you do not hold job"), "{again}");

    assert_eq!(
        calls_of(&app, &id).await?,
        [(
            "claude_code".to_owned(),
            Some("claude-opus-5-5".to_owned()),
            "done".to_owned()
        )]
    );
    let results = tool(&app, "test_results", json!({ "test_id": started.test_id })).await?;
    let total = &results["students"][0]["total"];
    assert_eq!(
        total["awarded"], 12.0,
        "3 by the key, then 3 + 3 + 3: {total}"
    );
    app.stop().await
}

#[tokio::test]
async fn a_job_given_back_or_kept_too_long_goes_on() -> Result<(), db::Error> {
    let app = App::start().await?;
    let pool = app.database.pool();
    let given_back = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    let forgotten = jobs::enqueue(pool, "test.echo", &json!({})).await?;
    let next = || tool(&app, "next_ai_job", json!({}));

    assert_eq!(next().await?["job"]["job_id"], given_back);
    let fail = |error: &str| json!({ "job_id": given_back, "error": error, "model_id": "claude-opus-5-5" });
    let empty = refused(&app, "fail_ai_job", fail(" ")).await?;
    assert!(empty.contains("`error`"), "{empty}");
    assert_eq!(
        tool(&app, "fail_ai_job", fail("not in English")).await?["job_id"],
        given_back
    );
    let failed = calls_of(&app, &json!(given_back)).await?;
    assert_eq!(failed[0].2, "failed");

    assert_eq!(next().await?["job"]["job_id"], forgotten);
    sqlx::query("UPDATE ai_jobs SET lease_until = now() - interval '1 second' WHERE id = $1")
        .bind(forgotten)
        .execute(pool)
        .await?;
    let no_api = |_| false;
    assert_eq!(jobs::expire_leases(pool, no_api).await?, 1);
    let late = json!({ "job_id": forgotten, "result": {}, "model_id": "claude-opus-5-5" });
    assert!(
        refused(&app, "finish_ai_job", late)
            .await?
            .contains("lease ran out")
    );
    let error: Option<String> = sqlx::query_scalar("SELECT error FROM ai_calls WHERE job_id = $1")
        .bind(forgotten)
        .fetch_one(pool)
        .await?;
    assert_eq!(error.as_deref(), Some(LEASE_RAN_OUT));

    // Both failed on Claude Code, so neither comes back to it.
    assert_eq!(next().await?["job"], Value::Null);
    app.stop().await
}

#[tokio::test]
async fn a_jobs_picture_comes_as_an_image_only_to_its_holder() -> Result<(), db::Error> {
    let app = App::start().await?;
    let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
    std::fs::create_dir_all(&app.assets_dir)?;
    std::fs::write(app.assets_dir.join("7.png"), png)?;
    std::fs::write(app.assets_dir.join("8.png"), png)?;
    let input = json!({ "pictures": ["7.png"] });
    let job = jobs::enqueue(app.database.pool(), "test.echo", &input).await?;
    let ask = |name: &str| json!({ "job_id": job, "name": name });

    let not_held = refused(&app, "ai_job_picture", ask("7.png")).await?;
    assert!(not_held.contains("you do not hold job"), "{not_held}");
    tool(&app, "next_ai_job", json!({})).await?;
    let other = refused(&app, "ai_job_picture", ask("8.png")).await?;
    assert!(other.contains("no picture named"), "{other}");

    let result = call(
        &app,
        "tools/call",
        json!({ "name": "ai_job_picture", "arguments": ask("7.png") }),
    )
    .await?;
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(
        result.get("structuredContent"),
        None,
        "Claude Code drops images beside it"
    );
    let image = &result["content"][0];
    assert_eq!(
        (image["type"].clone(), image["mimeType"].clone()),
        (json!("image"), json!("image/png"))
    );
    assert_eq!(image["data"], "iVBORwECAw==");
    app.stop().await
}
