//! `key_mismatches`: each gap answer the key marked wrong at a test,
//! grouped by the gap's line (across the exam's versions) and by the
//! answer as `grading::normalize` gives it, the way "add this answer to
//! the key" counts the same answer for other students.

use std::collections::HashMap;

use rmcp::Json;
use sqlx::PgConnection;

use super::{GapMismatch, MismatchAnswer, MismatchParams, ProposalState, WrongAnswer};
use crate::{
    AppState, db,
    exams::item::Item,
    grading::normalize,
    mcp::{
        pipeline::{Student, students_of},
        shared::{
            ToolResult, app_address, failed, fence_id, fenced, local_time, test_link, test_title,
        },
    },
    results::{
        feedback_prompt::{key_words, question},
        job,
        proposals::{Stored, lines_of, proposals_of, wrong_gaps},
        work::{Work, read_work},
    },
};

/// The wrong gap answers of test `params.test_id`.
pub async fn run(state: &AppState, params: MismatchParams) -> ToolResult<MismatchAnswer> {
    let mut connection = (state.pool.acquire().await).map_err(|e| failed("read a test", &e))?;
    let title = test_title(&mut connection, params.test_id).await?;
    drop(connection);
    let fence = fence_id()?;
    let (gaps, not_marked, last_check) = (read(state, &params, &fence).await)
        .map_err(|error| failed("read the wrong answers", &*error))??;
    Ok(Json(MismatchAnswer {
        test_id: params.test_id,
        title,
        fence,
        last_check: last_check.map(local_time),
        not_marked,
        gaps,
        link: test_link(&app_address(state), params.test_id),
    }))
}

/// What `run` reads: the gaps, the students not marked and the last
/// check; or the message for a student not of the test.
type Read = Result<(Vec<GapMismatch>, Vec<String>, Option<i64>), String>;

/// Reads the marked works of the students `params` names and groups their
/// wrong gap answers.
async fn read(state: &AppState, params: &MismatchParams, fence: &str) -> Result<Read, db::Error> {
    job::sweep(&state.pool).await?;
    let mut connection = state.pool.acquire().await?;
    let mut students = students_of(&mut connection, params.test_id).await?;
    if let Some(wanted) = params.student_id {
        students.retain(|(id, _, _)| *id == wanted);
        if students.is_empty() {
            return Ok(Err(format!(
                "student {wanted} is not a student of test {}: `test_status` lists them",
                params.test_id
            )));
        }
    }
    let (works, not_marked) = works(&mut connection, students).await?;
    let items: Vec<i64> = (works.iter())
        .flat_map(|(_, work)| wrong_gaps(work))
        .map(|gap| gap.item_id)
        .collect();
    let lines = lines_of(&mut connection, &items).await?;
    let proposals = proposals_of(&mut connection, params.test_id).await?;
    let last_check = sqlx::query_scalar!(
        "SELECT (extract(epoch FROM max(at)) * 1000)::bigint FROM key_checks
         WHERE assignment_id = $1 AND undone_at IS NULL",
        params.test_id
    )
    .fetch_one(&mut *connection)
    .await?;
    let mut grouped = Grouped::default();
    for (username, work) in &works {
        grouped.add(username, work, &lines);
    }
    Ok(Ok((
        grouped.finish(&proposals, fence),
        not_marked,
        last_check,
    )))
}

/// The marked works of `students` by username, and the usernames of those
/// started and not marked.
async fn works(
    connection: &mut PgConnection,
    students: Vec<Student>,
) -> Result<(Vec<(String, Work)>, Vec<String>), db::Error> {
    let mut works = Vec::new();
    let mut not_marked = Vec::new();
    for (_, username, attempt) in students {
        let Some(attempt) = attempt else { continue };
        match read_work(connection, attempt).await? {
            Some(work) if work.marked => works.push((username, work)),
            Some(_) => not_marked.push(username),
            None => {}
        }
    }
    Ok((works, not_marked))
}

/// A gap being grouped: what the answer shows of it, and its answers by
/// normalised text.
struct Gap {
    /// The gap as first met, without answers.
    shown: GapMismatch,
    /// Its line.
    line: i64,
    /// Normalised answer → the answer first met and the usernames.
    answers: Vec<(String, String, Vec<String>)>,
}

/// The wrong answers grouped by line, in the order first met.
#[derive(Default)]
struct Grouped {
    /// The gaps.
    gaps: Vec<Gap>,
}

impl Grouped {
    /// Adds the wrong gap answers of `username`'s `work`.
    fn add(&mut self, username: &str, work: &Work, lines: &HashMap<i64, i64>) {
        for wrong in wrong_gaps(work) {
            let Some(line) = lines.get(&wrong.item_id).copied() else {
                continue;
            };
            let Some(gap) = self.gap_of(line, work, wrong.item_id) else {
                continue;
            };
            let same = normalize(&wrong.answer);
            match gap.answers.iter_mut().find(|(text, _, _)| *text == same) {
                Some((_, _, students)) => students.push(username.to_owned()),
                None => gap
                    .answers
                    .push((same, wrong.answer, vec![username.to_owned()])),
            }
        }
    }

    /// The gap of line `line`, added from `item` of `work` when first met.
    fn gap_of(&mut self, line: i64, work: &Work, item: i64) -> Option<&mut Gap> {
        if !self.gaps.iter().any(|gap| gap.line == line) {
            self.gaps.push(Gap {
                shown: shown(work, item)?,
                line,
                answers: Vec::new(),
            });
        }
        self.gaps.iter_mut().find(|gap| gap.line == line)
    }

    /// The gaps with their answers, the most given first, each with its
    /// last proposal of `proposals`, fenced with `fence`.
    fn finish(self, proposals: &[Stored], fence: &str) -> Vec<GapMismatch> {
        let mut gaps = Vec::with_capacity(self.gaps.len());
        for mut gap in self.gaps {
            gap.answers
                .sort_by_key(|(_, _, students)| std::cmp::Reverse(students.len()));
            gap.shown.answers = (gap.answers.into_iter())
                .map(|(same, answer, students)| WrongAnswer {
                    answer: fenced(fence, &answer),
                    count: u32::try_from(students.len()).unwrap_or(u32::MAX),
                    students,
                    proposal: last_proposal(proposals, gap.line, &same),
                })
                .collect();
            gaps.push(gap.shown);
        }
        gaps
    }
}

/// The last proposal of the answer `same` to line `line` not withdrawn.
fn last_proposal(proposals: &[Stored], line: i64, same: &str) -> Option<ProposalState> {
    (proposals.iter().rev())
        .find(|each| each.line == line && each.normalized == same && each.status != "withdrawn")
        .map(|each| ProposalState {
            proposal_id: each.id,
            status: each.status.clone(),
        })
}

/// Gap `item` of `work` as the answer shows it, without answers.
fn shown(work: &Work, item: i64) -> Option<GapMismatch> {
    for section in &work.sections {
        for (number, exam_item) in (1_usize..).zip(&section.items) {
            if exam_item.id != item {
                continue;
            }
            let Item::GapFill {
                accepted_variants, ..
            } = &exam_item.item
            else {
                return None;
            };
            return Some(GapMismatch {
                item_id: item,
                part_id: section.id,
                place: format!("{}, question {number}", section.title),
                question: question(&exam_item.item),
                key: key_words(&exam_item.item),
                accepted_variants: accepted_variants.clone(),
                answers: Vec::new(),
            });
        }
    }
    None
}
