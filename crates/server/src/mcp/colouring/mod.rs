//! `colouring_work`: a student's colouring (Movers) as a PNG of the
//! strokes under the line art, as the student saw it, with the key's
//! guidance, the palette and counts, for Claude to mark it by the owner's
//! rules (`docs/MCP.md`, "Colouring (Movers)"). It marks nothing: the mark
//! goes through `set_mark` in `apply_changes`.
//!
//! The answer is a text block with the JSON and the image, no
//! `structuredContent`: Claude Code drops the images of a result that has
//! both (step 2).

mod colours;
mod draw;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rmcp::model::{CallToolResult, ContentBlock};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    shared::{app_address, failed, fence_id, fenced, student_name, test_title, work_link},
    student_work,
};
use crate::{
    AppState,
    exams::{exam::Section, item::Item},
    results::work::{Work, attempt_of},
};
use draw::{Colouring, Drawn};

/// What the share outside means, said in every answer.
const OUTSIDE_MEANS: &str = "ink on pixels reached from the picture's edge without crossing a \
     line: colour that ran off every object. A frame around the whole scene makes it small; \
     the picture decides, not this number.";

/// The input of `colouring_work`.
#[derive(Debug, Deserialize, JsonSchema)]
#[expect(
    clippy::struct_field_names,
    reason = "the names `student_work` and the other tools take for the same ids"
)]
pub struct Params {
    /// The test's id, from `list_tests`.
    pub test_id: i64,
    /// The student's id, from `list_students` or `test_status`.
    pub student_id: i64,
    /// The colouring's item id, from `student_work`.
    pub item_id: i64,
}

/// The JSON of the answer, beside the picture.
#[derive(Debug, Default, Serialize)]
struct Answer {
    /// The test's title.
    title: String,
    /// The username.
    username: String,
    /// Where it is, such as "Listening Part 5, question 1".
    place: String,
    /// The item's id.
    item_id: i64,
    /// The task the student read.
    task: String,
    /// What should be coloured how: the key's guidance for the teacher.
    key: String,
    /// The colours offered.
    palette: Vec<String>,
    /// Marks of a fully right picture.
    max: f64,
    /// Marks that count now; `null` until someone marks it.
    awarded: Option<f64>,
    /// The mark was set by a teacher (or by `set_mark`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    by_teacher: bool,
    /// The student drew something.
    drawn: bool,
    /// Why the answer or the line art could not be drawn, when so.
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
    /// The picture's size in pixels, when drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    picture: Option<[u32; 2]>,
    /// Ink per colour, in percent of the picture.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ink: Vec<InkRow>,
    /// All ink, in percent of the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    ink_percent: Option<f64>,
    /// The share of the ink outside every outlined area, in percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    outside_percent: Option<f64>,
    /// What `outside_percent` measures.
    #[serde(skip_serializing_if = "Option::is_none")]
    outside_means: Option<&'static str>,
    /// The id in the `<student-text-ID>` tags around a colour that is not
    /// in the palette (an answer can carry any text).
    fence: String,
    /// The teacher's page of the work.
    link: String,
}

/// The ink of one colour.
#[derive(Debug, Serialize)]
struct InkRow {
    /// A palette colour, or another, fenced.
    colour: String,
    /// In percent of the picture, after later strokes and the eraser.
    percent: f64,
}

/// The colouring `params.item_id` of the student's work at the test.
///
/// # Errors
///
/// The message for the model: no such test, student or colouring, not
/// started, or the server failed.
pub async fn run(state: &AppState, params: Params) -> Result<CallToolResult, String> {
    let (title, username, work) = read(state, &params).await?;
    let (section, number, item) = find(&work, params.item_id)?;
    let Item::ColourTask {
        prompt,
        asset_id,
        palette,
        key,
        points,
    } = item
    else {
        return Err(not_colouring(&work, params.item_id));
    };
    let mark = work
        .marks
        .iter()
        .find(|mark| mark.item_id == params.item_id);
    let text = (work.answers.iter())
        .find(|answer| answer.item_id == params.item_id)
        .map_or("", |answer| answer.answer.as_str());
    let mut answer = Answer {
        title,
        username,
        place: format!("{}, question {number}", section.title),
        item_id: params.item_id,
        task: prompt.clone(),
        key: key.clone(),
        palette: palette.clone(),
        max: mark.map_or_else(|| f64::from(*points), |mark| mark.max),
        awarded: mark.and_then(|mark| mark.awarded),
        by_teacher: mark.is_some_and(|mark| mark.by_teacher),
        drawn: !text.trim().is_empty(),
        fence: fence_id()?,
        link: work_link(&app_address(state), params.test_id, params.student_id),
        ..Answer::default()
    };
    let colouring = draw::parse(text).unwrap_or_else(|problem| {
        answer.problem = Some(problem);
        None
    });
    let drawn = match line_art(state, work.exam_id, asset_id).await? {
        Ok(bytes) => render(bytes, colouring).await?,
        Err(problem) => Err(problem),
    };
    respond(answer, drawn)
}

/// The test's title, the student's username and the work, graded first if
/// its time just ran out.
async fn read(state: &AppState, params: &Params) -> Result<(String, String, Work), String> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a work", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    let username = student_name(&mut connection, params.student_id).await?;
    let attempt = (attempt_of(&mut connection, params.test_id, params.student_id).await)
        .map_err(|error| failed("read a work", &error))?
        .ok_or_else(|| format!("{username} has not started test {}", params.test_id))?;
    drop(connection);
    let work = student_work::read(state, attempt)
        .await
        .map_err(|error| failed("read a work", &*error))?
        .ok_or_else(|| format!("{username}'s attempt is gone"))?;
    Ok((title, username, work))
}

/// The section, the number in it and the item `id` of `work`.
fn find(work: &Work, id: i64) -> Result<(&Section, usize, &Item), String> {
    for section in &work.sections {
        for (number, exam_item) in (1_usize..).zip(&section.items) {
            if exam_item.id == id {
                return Ok((section, number, &exam_item.item));
            }
        }
    }
    Err(not_colouring(work, id))
}

/// The message for an item `id` that is not a colouring of `work`, naming
/// those that are.
fn not_colouring(work: &Work, id: i64) -> String {
    let colourings: Vec<i64> = (work.sections.iter())
        .flat_map(|section| &section.items)
        .filter(|exam_item| matches!(exam_item.item, Item::ColourTask { .. }))
        .map(|exam_item| exam_item.id)
        .collect();
    if colourings.is_empty() {
        format!("item {id} is not a colouring, and this work has none")
    } else {
        format!("item {id} is not a colouring of this work; its colourings: {colourings:?}")
    }
}

/// The bytes of the line art `asset_id` of exam `exam_id`, or why it
/// cannot be drawn (not a PNG, missing file).
///
/// # Errors
///
/// The message for the model when the database failed.
async fn line_art(
    state: &AppState,
    exam_id: i64,
    asset_id: &str,
) -> Result<Result<Vec<u8>, String>, String> {
    let asset = sqlx::query!(
        "SELECT id, extension FROM exam_assets WHERE exam_id = $1 AND name = $2",
        exam_id,
        asset_id
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| failed("read a picture of the exam", &error))?;
    let Some(asset) = asset else {
        return Ok(Err(format!("the exam has no picture {asset_id:?}")));
    };
    if asset.extension != "png" {
        return Ok(Err(format!(
            "the line art is a {} file; this tool draws on PNG line art only: open the link",
            asset.extension
        )));
    }
    let path = state.assets_dir.join(format!("{}.png", asset.id));
    Ok(tokio::fs::read(&path).await.map_err(|error| {
        tracing::error!(%error, path = %path.display(), "colouring_work: line art unreadable");
        format!("the line art {asset_id:?} cannot be read; the app's log has the error")
    }))
}

/// `colouring` drawn under `line_art` off the async threads: a big line
/// art takes a moment.
///
/// # Errors
///
/// The message for the model when the drawing's thread failed.
async fn render(
    line_art: Vec<u8>,
    colouring: Option<Colouring>,
) -> Result<Result<Drawn, String>, String> {
    tokio::task::spawn_blocking(move || draw::draw(&line_art, colouring.as_ref()))
        .await
        .map_err(|error| failed("draw a colouring", &error))
}

/// The result: the JSON of `answer` with the counts of `drawn`, and its
/// picture.
///
/// # Errors
///
/// The message for the model when the JSON could not be written.
fn respond(mut answer: Answer, drawn: Result<Drawn, String>) -> Result<CallToolResult, String> {
    let picture = match drawn {
        Ok(drawn) => {
            add_counts(&mut answer, &drawn);
            Some(ContentBlock::image(
                STANDARD.encode(&drawn.png),
                "image/png",
            ))
        }
        Err(problem) => {
            answer.problem = Some(problem);
            None
        }
    };
    let json = serde_json::to_string(&answer).map_err(|error| failed("write an answer", &error))?;
    let content = std::iter::once(ContentBlock::text(json)).chain(picture);
    Ok(CallToolResult::success(content.collect()))
}

/// The counts of `drawn` in percent, a colour not in the palette fenced.
fn add_counts(answer: &mut Answer, drawn: &Drawn) {
    let area = f64::from(drawn.width) * f64::from(drawn.height);
    #[expect(
        clippy::cast_precision_loss,
        reason = "pixel counts are far below 2^52"
    )]
    let percent = |pixels: u64, of: f64| (pixels as f64 / of * 1000.0).round() / 10.0;
    let total: u64 = drawn.ink.iter().map(|ink| ink.pixels).sum();
    answer.picture = Some([drawn.width, drawn.height]);
    answer.ink = (drawn.ink.iter())
        .map(|ink| InkRow {
            colour: if answer
                .palette
                .iter()
                .any(|colour| colour.eq_ignore_ascii_case(&ink.colour))
            {
                ink.colour.clone()
            } else {
                fenced(&answer.fence, &ink.colour)
            },
            percent: percent(ink.pixels, area),
        })
        .collect();
    answer.ink_percent = Some(percent(total, area));
    #[expect(
        clippy::cast_precision_loss,
        reason = "pixel counts are far below 2^52"
    )]
    let total_f64 = total as f64;
    if total > 0 {
        answer.outside_percent = Some(percent(drawn.outside, total_f64));
        answer.outside_means = Some(OUTSIDE_MEANS);
    }
}
