//! The results of a test as CSV, for a spreadsheet: the rows of the table
//! (`table.rs`), one column pair per skill the test's marks have.
//!
//! Written by hand (RFC 4180: every field quoted, a quote doubled), since a
//! writer is a few lines. A field that a spreadsheet would run as a formula
//! (it starts with `=`, `+`, `-`, `@`, a tab or a line break, or their
//! full-width forms) gets a `'` in front, as OWASP advises:
//! <https://owasp.org/www-community/attacks/CSV_Injection>.

use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

use utoipa_axum::{router::OpenApiRouter, routes};

use super::{
    TAG, internal_error,
    table::{StudentResult, WorkState, test_results},
};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    exams::content::{ReportedSkill, to_text},
    login,
};

/// The first characters that make a spreadsheet read a cell as a formula.
const FORMULA_STARTS: [char; 11] = ['=', '+', '-', '@', '\t', '\r', '\n', '＝', '＋', '－', '＠'];

/// The route of the CSV with its OpenAPI operation.
pub(super) fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(results_csv))
}

/// The results of test `id` as a CSV file (UTF-8 with a byte order mark,
/// so Excel reads the Cyrillic of usernames).
#[utoipa::path(
    get,
    path = "/api/assignments/{id}/results.csv",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = OK, description = "The results", content_type = "text/csv", body = String),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test"),
    ),
)]
async fn results_csv(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, StatusCode> {
    login::require(&auth, Role::Teacher).await?;
    let results = test_results(&state, id)
        .await
        .map_err(|error| internal_error("export results", &*error))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let text = csv_of(&results).map_err(|error| internal_error("export results", &error))?;
    let disposition = format!("attachment; filename=\"test-{id}-results.csv\"");
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        text,
    )
        .into_response())
}

/// `results` as CSV text: a header, then a row per student.
///
/// # Errors
///
/// Fails when a skill does not serialize to its name.
pub fn csv_of(results: &[StudentResult]) -> Result<String, serde_json::Error> {
    let mut skills: Vec<ReportedSkill> = Vec::new();
    for skill in results.iter().flat_map(|result| &result.skills) {
        if !skills.contains(&skill.skill) {
            skills.push(skill.skill);
        }
    }
    let mut header: Vec<String> = ["student", "state", "stopped_at", "score", "max", "percent"]
        .map(str::to_owned)
        .to_vec();
    for skill in &skills {
        let name = to_text(skill)?;
        header.push(format!("{name}_score"));
        header.push(format!("{name}_max"));
    }
    header.push("waiting".to_owned());
    let mut text = String::from('\u{feff}');
    push_row(&mut text, &header);
    for result in results {
        push_row(&mut text, &row_of(result, &skills));
    }
    Ok(text)
}

/// The fields of `result`, with a pair per skill of `skills`.
fn row_of(result: &StudentResult, skills: &[ReportedSkill]) -> Vec<String> {
    let state = match result.state {
        WorkState::NotStarted => "not_started",
        WorkState::Answering => "answering",
        WorkState::Waiting => "waiting",
        WorkState::Marked => "marked",
    };
    let (score, max, percent) = result
        .total()
        .map_or_else(Default::default, |(awarded, max)| {
            let percent = if max > 0.0 {
                number(f64::round(awarded / max * 1000.0) / 10.0)
            } else {
                String::new()
            };
            (number(awarded), number(max), percent)
        });
    let mut row = vec![
        result.username.clone(),
        state.to_owned(),
        result.stopped_at.clone().unwrap_or_default(),
        score,
        max,
        percent,
    ];
    for skill in skills {
        match result.skills.iter().find(|marks| marks.skill == *skill) {
            Some(marks) => row.extend([number(marks.awarded), number(marks.max)]),
            None => row.extend([String::new(), String::new()]),
        }
    }
    row.push(if result.skills.is_empty() {
        String::new()
    } else {
        result.waiting.to_string()
    });
    row
}

/// `value` without a trailing `.0`: `7`, `7.5`.
fn number(value: f64) -> String {
    format!("{value}")
}

/// Appends `fields` as one CSV line, ended by CRLF.
fn push_row(text: &mut String, fields: &[String]) {
    let quoted: Vec<String> = fields.iter().map(|field| quote(field)).collect();
    text.push_str(&quoted.join(","));
    text.push_str("\r\n");
}

/// `field` quoted, with a `'` in front when a spreadsheet would read it as
/// a formula.
fn quote(field: &str) -> String {
    let guard = if field.starts_with(FORMULA_STARTS) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", field.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::{csv_of, quote};
    use crate::{
        exams::content::ReportedSkill,
        results::table::{SkillMarks, StudentResult, WorkState},
    };

    /// A result of `username` in `state` with `skills`.
    fn result(username: &str, state: WorkState, skills: Vec<SkillMarks>) -> StudentResult {
        StudentResult {
            student_id: 1,
            username: username.to_owned(),
            state,
            attempt: None,
            stopped_at: None,
            skills,
            waiting: 0,
            flag: None,
            claude_flag: None,
        }
    }

    #[test]
    fn a_field_a_spreadsheet_would_run_is_written_as_text() {
        assert_eq!(quote("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(quote("-2+3"), "\"'-2+3\"");
        assert_eq!(quote("＠cmd"), "\"'＠cmd\"");
        assert_eq!(quote("Аня"), "\"Аня\"");
    }

    #[test]
    fn a_row_per_student_with_a_pair_of_columns_per_skill() -> Result<(), serde_json::Error> {
        let reading = SkillMarks {
            skill: ReportedSkill::Reading,
            awarded: 7.5,
            max: 10.0,
            waiting: 0,
        };
        let results = [
            result("ann", WorkState::Marked, vec![reading]),
            result("bob", WorkState::NotStarted, Vec::new()),
        ];
        let text = csv_of(&results)?;
        let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!(
            lines,
            [
                "\"student\",\"state\",\"stopped_at\",\"score\",\"max\",\"percent\",\
                 \"reading_score\",\"reading_max\",\"waiting\"",
                "\"ann\",\"marked\",\"\",\"7.5\",\"10\",\"75\",\"7.5\",\"10\",\"0\"",
                "\"bob\",\"not_started\",\"\",\"\",\"\",\"\",\"\",\"\",\"\"",
            ]
        );
        Ok(())
    }
}
