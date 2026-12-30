//! `behaviour_timeline`: the numbers of a student's behaviour at a test
//! that the `integrity-review` skill read from its `review.py` (`away`,
//! `parts`, `returns`, `pace`, `where`, `translated`, `listening`,
//! `writing`, `replay`, `devices`, `timeline`), computed by the server
//! (`integrity::timeline`). The raw events overflow an answer; this shape
//! is what the review reads (owner, 2026-12-27). The student's own texts
//! in it (answers, refused pastes) come fenced as data.

use rmcp::Json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::shared::{
    ToolResult, app_address, failed, fence_id, fenced, student_name, test_title, work_link,
};
use crate::{
    AppState,
    integrity::timeline::{
        Data, away, devices, every, listening, load::load, local_day, local_moment, pace, parts,
        replay, returns, translated, window, writing,
    },
};

/// A report of the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Report {
    /// Each leave, its length, the parts around it, the minute after.
    Away,
    /// Per part: first seen, visits, time on screen, answer pace, marks
    /// against the peers.
    Parts,
    /// Read questions answered within 2 s of a return, against reading
    /// time.
    Returns,
    /// Each read part's pace against the peers, and the pace inversion.
    Pace,
    /// Each time the browser translated the page, and the questions
    /// answered while it was translated.
    Translated,
    /// Each Listening answer against the moments its answer is heard.
    Listening,
    /// Each Writing text: speed, saves, the largest insert, deletions,
    /// the keyboard's counts, the pauses placed in the text.
    Writing,
    /// Every save of `item`, else of every answer of `part` with saves,
    /// else of every Writing answer: what it removed and put in, the text
    /// at each pause; at most 200. Only when named.
    Replay,
    /// Every browser of the attempt: screen, model, page loads, and the
    /// other attempts taken on it.
    Devices,
    /// Every event with its gap, the part on screen and the question, at
    /// most 200. Only when named.
    Timeline,
}

/// The reports given when none are named: all but `replay` and
/// `timeline`, which can be long (owner, 2026-12-29).
const DEFAULT: [Report; 8] = [
    Report::Away,
    Report::Parts,
    Report::Returns,
    Report::Pace,
    Report::Translated,
    Report::Listening,
    Report::Writing,
    Report::Devices,
];

/// The input of `behaviour_timeline`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Params {
    /// The test's id.
    pub test_id: i64,
    /// The student's id.
    pub student_id: i64,
    /// Only this part: its `part_id` from `student_work`. `pace` lists the
    /// part that holds it and keeps its inversion over every part.
    pub part: Option<i64>,
    /// `replay` only: one question's saves, its `item_id` from
    /// `student_work`; when left out, every answer of `part` with saves,
    /// else every Writing answer (the others are named).
    pub item: Option<i64>,
    /// `replay`, `timeline` and the window list at most 200 lines: the
    /// lines to leave out, to read on past them (200, 400, ...).
    pub skip: Option<usize>,
    /// The reports wanted; all but `replay` and `timeline` when left out.
    pub reports: Option<Vec<Report>>,
    /// With `to`, a window: where the student was between two local times
    /// of the attempt's day, such as `10:41:05`.
    pub from: Option<String>,
    /// The window's end, a local time such as `10:45:47`.
    pub to: Option<String>,
}

/// The answer of `behaviour_timeline`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Answer {
    /// The test's id.
    pub test_id: i64,
    /// The student's id.
    pub student_id: i64,
    /// The username.
    pub username: String,
    /// The test's title.
    pub title: String,
    /// The day the clock times below are on, with the PC's offset; empty
    /// when the attempt has no events.
    pub day: String,
    /// The attempts compared with: of this test, and of other tests that
    /// share questions with it.
    pub peers: Peers,
    /// The id of the `<student-text-ID>` tags around the student's texts
    /// shown: answers and refused pastes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fence: Option<String>,
    /// Each leave of the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<Vec<away::Leave>>,
    /// Each part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<parts::Parts>,
    /// The answers right after returns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returns: Option<returns::Returns>,
    /// The pace of the read parts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pace: Option<pace::Pace>,
    /// Each translation of the page by the browser, with the questions
    /// answered during it: annulled when it came after the app blocked
    /// translation (2026-12-28), the app's fault before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated: Option<Vec<translated::Translation>>,
    /// Each Listening answer against its clues (before, in time, far),
    /// counted by its moment against the recording's end, and the batches
    /// entered after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listening: Option<listening::report::Listening>,
    /// Each Writing text and how it was typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writing: Option<Vec<writing::Text>>,
    /// The saves of the answers asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<replay::Replay>,
    /// Every browser of the attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<devices::Browser>>,
    /// Every event of the attempt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeline: Option<every::Timeline>,
    /// The window asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<window::Window>,
    /// The teacher's page of the work.
    pub link: String,
}

/// How many attempts the numbers are compared with.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Peers {
    /// Other attempts of this test.
    pub same_test: usize,
    /// Attempts of other tests sharing questions by content.
    pub other_tests: usize,
}

/// The timeline of `params.student_id` at `params.test_id`.
pub async fn run(state: &AppState, params: Params) -> ToolResult<Answer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a timeline", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let username = student_name(&mut connection, params.student_id).await?;
    let attempt = attempt_of(&mut connection, params.test_id, params.student_id).await?;
    let data = (load(&mut connection, attempt).await)
        .map_err(|error| failed("read a timeline", &*error))?;
    let wanted = params.reports.as_deref().unwrap_or(&DEFAULT);
    let browsers = if wanted.contains(&Report::Devices) {
        let rows = (devices::load(&mut connection, attempt).await)
            .map_err(|error| failed("read the devices", &error))?;
        Some(devices::report(attempt, &rows))
    } else {
        None
    };
    drop(connection);
    let first = data.own().events.first().map(|event| event.at);
    let span = window_span(first, params.from.as_deref(), params.to.as_deref())?;
    if let Some(part) = params.part
        && !(data.own().items.iter())
            .any(|item| data.items.get(item).is_some_and(|i| i.section_id == part))
    {
        return Err(format!(
            "part {part} is not in this test: `student_work` gives each question's part_id"
        ));
    }
    if let Some(item) = params.item
        && !data.own().items.contains(&item)
    {
        return Err(format!(
            "item {item} is not in this test: `student_work` gives each question's item_id"
        ));
    }
    let mut answer = reports(&data, wanted, &params);
    answer.devices = browsers;
    answer.window = span.map(|span| window::report(&data, span, params.skip.unwrap_or(0)));
    fence_texts(&mut answer)?;
    answer.peers = peers(&data);
    answer.day = first.map_or_else(String::new, local_day);
    answer.link = work_link(&app_address(state), params.test_id, params.student_id);
    Ok(Json(Answer {
        test_id: params.test_id,
        student_id: params.student_id,
        username,
        title,
        ..answer
    }))
}

/// The student's attempt at the test, or the message when not started.
async fn attempt_of(connection: &mut PgConnection, test: i64, student: i64) -> Result<i64, String> {
    sqlx::query_scalar!(
        "SELECT id FROM exam_attempts
         WHERE assignment_id = $1 AND student_id = $2 AND replaced_at IS NULL",
        test,
        student
    )
    .fetch_optional(connection)
    .await
    .map_err(|error| failed("read an attempt", &error))?
    .ok_or_else(|| format!("student {student} has not started test {test}: no timeline yet"))
}

/// The window `from`..`to` on the day of the attempt's first event, in
/// milliseconds; none when neither is given.
fn window_span(
    first: Option<i64>,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Option<(i64, i64)>, String> {
    let (from, to) = match (from, to) {
        (None, None) => return Ok(None),
        (Some(from), Some(to)) => (from, to),
        _ => return Err("a window needs both `from` and `to`".to_owned()),
    };
    let first = first.ok_or("the attempt has no events, so no window")?;
    let read = |clock: &str| {
        local_moment(first, clock)
            .ok_or_else(|| format!("`{clock}` is not a local time such as 10:41:05"))
    };
    let (from, to) = (read(from)?, read(to)?);
    if from > to {
        return Err("`from` comes after `to`".to_owned());
    }
    Ok(Some((from, to)))
}

/// The reports `wanted` of `data`, limited to `params.part` (and `replay`
/// to `params.item`, the long ones past `params.skip`), the student's
/// texts not fenced yet, without the devices.
fn reports(data: &Data, wanted: &[Report], params: &Params) -> Answer {
    let has = |report: Report| wanted.contains(&report);
    let (part, item, skip) = (params.part, params.item, params.skip.unwrap_or(0));
    Answer {
        test_id: 0,
        student_id: 0,
        username: String::new(),
        title: String::new(),
        day: String::new(),
        peers: Peers {
            same_test: 0,
            other_tests: 0,
        },
        fence: None,
        away: has(Report::Away).then(|| away::report(data, part)),
        parts: has(Report::Parts).then(|| parts::report(data, part)),
        returns: has(Report::Returns).then(|| returns::report(data, part)),
        pace: has(Report::Pace).then(|| pace::report(data, part)),
        translated: has(Report::Translated).then(|| translated::report(data, part)),
        listening: has(Report::Listening).then(|| listening::report::report(data, part)),
        writing: has(Report::Writing).then(|| writing::report(data, part)),
        replay: has(Report::Replay).then(|| replay::report(data, item, part, skip)),
        devices: None,
        timeline: has(Report::Timeline).then(|| every::report(data, part, skip)),
        window: None,
        link: String::new(),
    }
}

/// Fences every text of the student in `answer`: the answers in `parts`,
/// the refused pastes in `away`, `window` and `timeline`, and the texts of
/// `writing` and `replay`, one fence id for all, drawn only when there is
/// a text.
fn fence_texts(answer: &mut Answer) -> Result<(), String> {
    let Answer {
        parts,
        away,
        window,
        timeline,
        writing,
        replay,
        fence: answer_fence,
        ..
    } = answer;
    let mut slots = texts_of_reads(parts.as_mut(), away.as_mut(), window.as_mut());
    let in_timeline = (timeline.iter_mut())
        .flat_map(|found| found.events.iter_mut())
        .map(|line| &mut line.refused_text);
    slots.extend(in_timeline);
    slots.extend(texts_of_writing(writing.as_mut(), replay.as_mut()));
    let mut fence: Option<String> = None;
    for slot in slots {
        if let Some(text) = slot.take() {
            let id = match &fence {
                Some(id) => id.clone(),
                None => fence.insert(fence_id()?).clone(),
            };
            *slot = Some(fenced(&id, &text));
        }
    }
    *answer_fence = fence;
    Ok(())
}

/// The student's texts in `parts`, `away` and `window`.
fn texts_of_reads<'a>(
    parts: Option<&'a mut parts::Parts>,
    away: Option<&'a mut Vec<away::Leave>>,
    window: Option<&'a mut window::Window>,
) -> Vec<&'a mut Option<String>> {
    let answers = (parts.into_iter())
        .flat_map(|found| found.parts.iter_mut())
        .flat_map(|line| line.questions.iter_mut())
        .map(|question| &mut question.answer);
    let after_returns = (away.into_iter())
        .flatten()
        .flat_map(|leave| leave.text_next_60s.iter_mut())
        .map(|text| &mut text.refused_text);
    let in_window = (window.into_iter())
        .flat_map(|found| {
            found
                .paragraphs_before
                .iter_mut()
                .chain(found.events.iter_mut())
        })
        .map(|moment| &mut moment.refused_text);
    answers.chain(after_returns).chain(in_window).collect()
}

/// The student's texts in `writing` and `replay`.
fn texts_of_writing<'a>(
    writing: Option<&'a mut Vec<writing::Text>>,
    replay: Option<&'a mut replay::Replay>,
) -> Vec<&'a mut Option<String>> {
    let mut slots: Vec<&mut Option<String>> = Vec::new();
    for text in writing.into_iter().flatten() {
        slots.extend(
            text.largest_insert
                .iter_mut()
                .map(|insert| &mut insert.text),
        );
        for pause in &mut text.pauses {
            slots.push(&mut pause.context);
            slots.push(&mut pause.then_deletes);
        }
    }
    let saves = (replay.into_iter())
        .flat_map(|found| found.answers.iter_mut())
        .flat_map(|answer| answer.lines.iter_mut());
    for save in saves {
        slots.push(&mut save.deleted);
        slots.push(&mut save.inserted);
        slots.push(&mut save.text_at_pause);
    }
    slots
}

/// How many peers came from this test and from others.
fn peers(data: &Data) -> Peers {
    let own_test = data.own().test_id;
    let (same_test, other_tests) = data.peers().fold((0, 0), |(same, other), (_, peer)| {
        if peer.test_id == own_test {
            (same + 1, other)
        } else {
            (same, other + 1)
        }
    });
    Peers {
        same_test,
        other_tests,
    }
}
