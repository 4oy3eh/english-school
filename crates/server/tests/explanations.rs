//! Integration tests of the explanations of items (step 4.3) with fake
//! providers: drafts on random published items the AI can explain, marked
//! by the teacher and counted; a mark that does not fit refused; an
//! approved text in the preview, stale once its question changes; a result
//! over its length failed and drafted again. What the AI is shown, the
//! prompt, the check of a result and the statistics are tested in
//! `src/explanations/prompt_tests.rs` and `stats_tests.rs`.

mod ai_fixture;
mod common;
mod exam_fixture;

use std::collections::BTreeSet;

use ai_fixture::{Marker, order, run};
use axum::http::StatusCode;
use common::App;
use serde_json::{Value, json};
use server::{ai::provider::ProviderName, db};

/// The teacher's session, the published made-up exam and `OpenAI` alone in
/// the providers' order.
async fn set_up(app: &App) -> Result<(String, i64), db::Error> {
    let teacher = app.login("teacher").await?;
    let exam = exam_fixture::import(app).await?;
    let publish = format!("/api/exams/{exam}/publish");
    let (status, _, _) = app.call("POST", &publish, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    order(app.database.pool(), &[ProviderName::OpenAi]).await?;
    Ok((teacher, exam))
}

/// Asks for `count` drafts as `who`; the status and the answer.
async fn ask(app: &App, who: &str, count: usize) -> Result<(StatusCode, Value), db::Error> {
    let body = json!({ "count": count });
    let (status, answer, _) =
        (app.call("POST", "/api/explanations/drafts", Some(who), Some(body))).await?;
    Ok((status, answer))
}

/// The drafts waiting for a mark and the statistics, as the teacher.
async fn listed(app: &App, teacher: &str) -> Result<Value, db::Error> {
    let (status, answer, _) = app
        .call("GET", "/api/explanations", Some(teacher), None)
        .await?;
    assert_eq!(status, StatusCode::OK);
    Ok(answer)
}

/// Marks draft `job` with `body` as `who`; the status and the draft.
async fn mark(
    app: &App,
    who: &str,
    job: &Value,
    body: Value,
) -> Result<(StatusCode, Value), db::Error> {
    let uri = format!("/api/explanations/{job}/review");
    let (status, draft, _) = app.call("PUT", &uri, Some(who), Some(body)).await?;
    Ok((status, draft))
}

/// The approved explanations of exam `exam`'s current version.
async fn approved(app: &App, teacher: &str, exam: i64) -> Result<Vec<Value>, db::Error> {
    let uri = format!("/api/exams/{exam}/explanations");
    let (status, list, _) = app.call("GET", &uri, Some(teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    Ok(list.as_array().cloned().unwrap_or_default())
}

/// The value of `key` in each of `list`.
fn each<'a>(list: &'a Value, key: &str) -> Vec<&'a Value> {
    (list.as_array().into_iter().flatten())
        .map(|entry| &entry[key])
        .collect()
}

/// Texts over the limit of either length: refused.
fn too_long() -> Value {
    let long = vec!["word"; 151].join(" ");
    json!({ "en": long, "uk": long, "ru": long })
}

/// The corrected texts of the tests.
fn corrected() -> Value {
    json!({ "en": "Ben says he likes tea.", "uk": "Бен каже, що любить чай.", "ru": "Бен говорит, что любит чай." })
}

#[tokio::test]
async fn a_batch_of_random_items_is_drafted_marked_and_counted() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (teacher, exam) = set_up(&app).await?;
    let (status, queued) = ask(&app, &teacher, 10).await?;
    assert_eq!(status, StatusCode::OK);
    let drafts = &queued["drafts"];
    // Only Reading and Use of English without pictures: the matching
    // question, the key word transformation and the word formation.
    let types: BTreeSet<&str> = (drafts.as_array().into_iter().flatten())
        .filter_map(|draft| draft["section"]["items"][0]["item"]["item_type"].as_str())
        .collect();
    assert_eq!(
        types,
        BTreeSet::from(["gap_fill", "key_word_transformation", "matching"])
    );
    assert!(each(drafts, "ai").iter().all(|state| **state == "queued"));
    assert!(
        each(drafts, "language")
            .iter()
            .all(|language| **language == "en")
    );

    assert_eq!(
        run(
            &app,
            &Marker::explainer(ProviderName::OpenAi, Some(too_long()))
        )
        .await?,
        3
    );
    let done = Marker::explainer(ProviderName::OpenAi, Some(corrected()));
    assert_eq!(run(&app, &done).await?, 0, "a failed job is not run again");
    mark_three(&app, &teacher, exam).await?;
    app.stop().await
}

/// Drafts all three again after their failure, marks them satisfied,
/// unsatisfied with a correction and unused, and checks the counts and the
/// preview.
async fn mark_three(app: &App, teacher: &str, exam: i64) -> Result<(), db::Error> {
    let drafts = listed(app, teacher).await?["drafts"].clone();
    assert!(each(&drafts, "ai").iter().all(|state| **state == "failed"));
    let errors = each(&drafts, "error");
    assert!(
        errors.iter().all(|error| error
            .as_str()
            .is_some_and(|text| text.contains("words; at most"))),
        "{errors:?}"
    );
    assert_eq!(
        ask(app, teacher, 10).await?.0,
        StatusCode::OK,
        "failed items are drafted again"
    );
    assert_eq!(
        run(
            app,
            &Marker::explainer(ProviderName::OpenAi, Some(corrected()))
        )
        .await?,
        3
    );
    let listing = listed(app, teacher).await?;
    let done: Vec<Value> = listing["drafts"].as_array().cloned().unwrap_or_default();
    assert_eq!(done.len(), 3, "the failed drafts left the queue");
    assert!(done.iter().all(|draft| draft["ai"] == "done"));
    assert_eq!(
        (done[0]["words"].clone(), done[0]["model_id"].clone()),
        (json!(5), json!("openai-model"))
    );
    let marks = [
        json!({ "satisfied": true }),
        json!({ "satisfied": false, "reason": "too_long", "comment": "One sentence is enough.",
                "texts": { "en": "Ben likes tea.", "uk": "Бен любить чай.", "ru": "Бен любит чай." } }),
        json!({ "satisfied": false, "reason": "not_needed", "comment": "The answer is in the text." }),
    ];
    for (draft, body) in done.iter().zip(marks) {
        let (status, marked) = mark(app, teacher, &draft["job_id"], body).await?;
        assert_eq!(status, StatusCode::OK);
        assert!(marked["review"].is_object());
    }
    check_counts(app, teacher, exam).await
}

/// The counts after one satisfied mark, one too long and one not needed;
/// the two approved texts in the preview.
async fn check_counts(app: &App, teacher: &str, exam: i64) -> Result<(), db::Error> {
    let listing = listed(app, teacher).await?;
    assert_eq!(
        listing["drafts"],
        json!([]),
        "marked drafts leave the queue"
    );
    let stats = &listing["stats"];
    assert_eq!(
        (stats["reviewed"].clone(), stats["satisfied"].clone()),
        (json!(3), json!(1))
    );
    let reasons: Vec<(&Value, &Value)> = (stats["reasons"].as_array().into_iter().flatten())
        .filter(|each| each["count"] != 0)
        .map(|each| (&each["reason"], &each["count"]))
        .collect();
    assert_eq!(
        reasons,
        vec![
            (&json!("too_long"), &json!(1)),
            (&json!("not_needed"), &json!(1))
        ]
    );
    let shown = approved(app, teacher, exam).await?;
    let texts: BTreeSet<&str> = shown
        .iter()
        .filter_map(|each| each["text"].as_str())
        .collect();
    assert_eq!(
        texts,
        BTreeSet::from(["Ben likes tea.", "Ben says he likes tea."])
    );
    assert!(
        shown
            .iter()
            .all(|each| each["stale"] == false && each["language"] == "en")
    );
    assert_eq!(
        ask(app, teacher, 10).await?.0,
        StatusCode::UNPROCESSABLE_ENTITY,
        "nothing is left"
    );
    Ok(())
}

#[tokio::test]
async fn a_mark_that_does_not_fit_or_comes_before_the_ai_is_refused() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (teacher, _) = set_up(&app).await?;
    assert_eq!(
        ask(&app, &teacher, 0).await?.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        ask(&app, &teacher, 51).await?.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, queued) = ask(&app, &teacher, 1).await?;
    let job = queued["drafts"][0]["job_id"].clone();
    let satisfied = json!({ "satisfied": true });
    let (early, _) = mark(&app, &teacher, &job, satisfied.clone()).await?;
    assert_eq!(
        early,
        StatusCode::UNPROCESSABLE_ENTITY,
        "the AI has not written it"
    );
    run(
        &app,
        &Marker::explainer(ProviderName::OpenAi, Some(corrected())),
    )
    .await?;
    refuse_misfits(&app, &teacher, &job).await?;
    app.stop().await
}

/// Refuses every mark of done draft `job` that does not fit, a mark of an
/// unknown draft, then marks it satisfied and again unsatisfied.
async fn refuse_misfits(app: &App, teacher: &str, job: &Value) -> Result<(), db::Error> {
    let satisfied = json!({ "satisfied": true });
    let refused = [
        json!({ "satisfied": true, "comment": "Fine." }),
        json!({ "satisfied": true, "texts": corrected() }),
        json!({ "satisfied": false, "comment": "Too long." }),
        json!({ "satisfied": false, "reason": "too_long" }),
        json!({ "satisfied": false, "reason": "too_long", "comment": "  " }),
        json!({ "satisfied": false, "reason": "wrong", "comment": "No.",
                "texts": { "en": "Yes.", "uk": "", "ru": "Да." } }),
    ];
    for body in refused {
        assert_eq!(
            mark(app, teacher, job, body.clone()).await?.0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}"
        );
    }
    assert_eq!(
        mark(app, teacher, &json!(999_999), satisfied.clone())
            .await?
            .0,
        StatusCode::NOT_FOUND
    );
    let (status, draft) = mark(app, teacher, job, satisfied).await?;
    assert_eq!(
        (status, draft["review"]["approved"].clone()),
        (StatusCode::OK, corrected())
    );
    let again = json!({ "satisfied": false, "reason": "wrong", "comment": "Ben dislikes tea." });
    let (status, draft) = mark(app, teacher, job, again).await?;
    assert_eq!(
        (status, draft["review"]["approved"].clone()),
        (StatusCode::OK, Value::Null),
        "marked again"
    );
    Ok(())
}

#[tokio::test]
async fn students_get_no_explanation_and_no_draft() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (teacher, exam) = set_up(&app).await?;
    let (_, queued) = ask(&app, &teacher, 1).await?;
    let job = queued["drafts"][0]["job_id"].clone();
    let student = app.login("student").await?;
    let calls = [
        ("GET", "/api/explanations".to_owned(), None),
        (
            "POST",
            "/api/explanations/drafts".to_owned(),
            Some(json!({ "count": 1 })),
        ),
        (
            "PUT",
            format!("/api/explanations/{job}/review"),
            Some(json!({ "satisfied": true })),
        ),
        ("GET", format!("/api/exams/{exam}/explanations"), None),
    ];
    for (method, uri, body) in calls {
        let (status, _, _) = app.call(method, &uri, Some(&student), body).await?;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
    }
    app.stop().await
}

#[tokio::test]
async fn an_approved_text_goes_stale_once_its_question_changes() -> Result<(), db::Error> {
    let app = App::start().await?;
    let (teacher, exam) = set_up(&app).await?;
    let (_, queued) = ask(&app, &teacher, 10).await?;
    run(
        &app,
        &Marker::explainer(ProviderName::OpenAi, Some(corrected())),
    )
    .await?;
    for job in each(&queued["drafts"], "job_id") {
        mark(&app, &teacher, job, json!({ "satisfied": true })).await?;
    }
    let draft = format!("/api/exams/{exam}/draft");
    let (status, copy, _) = app.call("POST", &draft, Some(&teacher), None).await?;
    assert_eq!(status, StatusCode::OK);
    let shown = approved(&app, &teacher, exam).await?;
    assert_eq!(shown.len(), 3, "the draft's copies keep their texts");
    assert!(shown.iter().all(|each| each["stale"] == false));
    let matching =
        (copy["sections"][1]["items"][0]["id"].as_i64()).ok_or("the matching question")?;
    let changed = json!({ "item_type": "matching", "prompt": "Who likes coffee?", "correct": "B" });
    let uri = format!("/api/exams/{exam}/draft/items/{matching}");
    let (status, _, _) = app.call("PUT", &uri, Some(&teacher), Some(changed)).await?;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stale: Vec<(i64, bool)> = (approved(&app, &teacher, exam).await?.iter())
        .filter_map(|each| Some((each["item_id"].as_i64()?, each["stale"].as_bool()?)))
        .filter(|(_, stale)| *stale)
        .collect();
    assert_eq!(stale, vec![(matching, true)]);
    let language = json!({ "language": "uk" });
    app.call(
        "PUT",
        "/api/ai/feedback-language",
        Some(&teacher),
        Some(language),
    )
    .await?;
    let shown = approved(&app, &teacher, exam).await?;
    assert!(
        shown
            .iter()
            .all(|each| each["language"] == "uk" && each["text"] == "Бен каже, що любить чай.")
    );
    app.stop().await
}
