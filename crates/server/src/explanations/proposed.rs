//! Drafts written outside the app's queue: by Claude Code in its own
//! context window, through MCP (`propose_explanation`, `docs/MCP.md` group
//! F). Each is stored as an `item.explain` job already done, with the model
//! id in its `ai_calls` row, so the teacher's review, the statistics and
//! the preview read it as any draft (domain rule 1: only a teacher's mark
//! approves it). A draft no teacher has marked can be withdrawn; it then
//! leaves the queue and is kept.

use serde_json::json;
use sqlx::PgConnection;

use super::prompt::{Basis, KIND, Length, Texts, basis, shown_language};
use crate::{
    ai::settings::FeedbackLanguage,
    db,
    exams::{
        content::{Level, Stimulus, from_text},
        item::Item,
    },
};

/// The item a draft would explain.
#[derive(Debug, Clone)]
pub struct Target {
    /// The exam.
    pub exam_id: i64,
    /// The item.
    pub item_id: i64,
    /// `COALESCE(lineage, id)` of the item.
    pub line: i64,
    /// The exam's title in the item's version.
    pub exam_title: String,
    /// Where it is, such as "Reading Part 2, question 3".
    pub place: String,
    /// Its version was published (now or before), not a draft.
    pub published: bool,
    /// What a draft explains; `None` for what the app does not explain
    /// (listening, a picture, writing, colouring, the reasoning test).
    pub basis: Option<Basis>,
    /// The language the teacher judges the draft in.
    pub language: FeedbackLanguage,
}

/// The school's language, its settings row held so two drafts of one
/// item, or a random batch, are not written at once.
async fn locked_language(connection: &mut PgConnection) -> Result<FeedbackLanguage, db::Error> {
    let code = sqlx::query_scalar!("SELECT feedback_language FROM school_settings FOR UPDATE")
        .fetch_one(connection)
        .await?;
    Ok(FeedbackLanguage::parse(&code).ok_or_else(|| format!("unknown language {code}"))?)
}

/// Item `item` as a draft would explain it, with the school's settings
/// row held until the transaction ends; `None` when there is no such item.
///
/// # Errors
///
/// Fails when the database fails or holds content it cannot read.
pub async fn target(connection: &mut PgConnection, item: i64) -> Result<Option<Target>, db::Error> {
    let school = locked_language(connection).await?;
    let Some(row) = sqlx::query!(
        r#"SELECT v.exam_id, v.title AS exam_title, v.level, v.state, s.title, s.skill,
                  s.stimulus, i.content, COALESCE(i.lineage, i.id) AS "line!",
                  (SELECT count(*) FROM exam_items o
                   WHERE o.section_id = s.id AND o.position <= i.position) AS "number!"
           FROM exam_items i
           JOIN exam_sections s ON s.id = i.section_id
           JOIN exam_versions v ON v.id = s.version_id
           WHERE i.id = $1"#,
        item
    )
    .fetch_optional(connection)
    .await?
    else {
        return Ok(None);
    };
    let level: Level = from_text(&row.level)?;
    let stimulus: Stimulus = serde_json::from_value(row.stimulus)?;
    let mut content: Item = serde_json::from_value(row.content)?;
    content.for_level(level);
    Ok(Some(Target {
        exam_id: row.exam_id,
        item_id: item,
        line: row.line,
        exam_title: row.exam_title,
        place: format!("{}, question {}", row.title, row.number),
        published: row.state != "draft",
        basis: basis(level, from_text(&row.skill)?, &stimulus, &content),
        language: shown_language(level, school),
    }))
}

/// What the item's line has already that a new draft would clash with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Existing {
    /// A draft waits: the AI writes it (`written` false), or no teacher
    /// has marked it yet.
    Waiting {
        /// The draft's job.
        job_id: i64,
        /// Its text is written.
        written: bool,
    },
    /// The text last approved, for the same question as now.
    Approved {
        /// The draft it was approved from.
        job_id: i64,
        /// The text in the language the teacher judges in.
        text: String,
    },
    /// The teacher's last mark of the line: not worth explaining, unused.
    NotNeeded {
        /// The draft marked so.
        job_id: i64,
        /// The teacher's words.
        comment: String,
    },
}

/// A draft of `target`'s line that waits, withdrawn and failed ones aside.
async fn waiting(
    connection: &mut PgConnection,
    target: &Target,
) -> Result<Option<Existing>, sqlx::Error> {
    let row = sqlx::query!(
        "SELECT e.job_id, j.status FROM explanation_jobs e
         JOIN ai_jobs j ON j.id = e.job_id
         LEFT JOIN explanation_reviews r ON r.job_id = e.job_id
         WHERE e.exam_id = $1 AND e.line = $2 AND e.withdrawn_at IS NULL
           AND r.job_id IS NULL AND j.status <> 'failed'
         ORDER BY e.job_id DESC LIMIT 1",
        target.exam_id,
        target.line
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| Existing::Waiting {
        job_id: row.job_id,
        written: row.status == "done",
    }))
}

/// The text last approved for `target`'s line, when its question is the
/// same as `seen`.
async fn approved(
    connection: &mut PgConnection,
    target: &Target,
    seen: &Basis,
) -> Result<Option<Existing>, db::Error> {
    let row = sqlx::query!(
        r#"SELECT e.job_id, e.basis, r.approved AS "approved!"
           FROM explanation_jobs e JOIN explanation_reviews r ON r.job_id = e.job_id
           WHERE e.exam_id = $1 AND e.line = $2 AND r.approved IS NOT NULL
           ORDER BY r.reviewed_at DESC, r.job_id DESC LIMIT 1"#,
        target.exam_id,
        target.line
    )
    .fetch_optional(connection)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let basis: Basis = serde_json::from_value(row.basis)?;
    let texts: Texts = serde_json::from_value(row.approved)?;
    Ok((basis == *seen).then(|| Existing::Approved {
        job_id: row.job_id,
        text: texts.get(target.language).to_owned(),
    }))
}

/// The teacher's last mark of `target`'s line, when it said "not worth
/// explaining" and approved no text.
async fn not_needed(
    connection: &mut PgConnection,
    target: &Target,
) -> Result<Option<Existing>, sqlx::Error> {
    let row = sqlx::query!(
        "SELECT r.job_id, r.reason, r.comment, r.approved IS NULL AS \"unused!\"
         FROM explanation_jobs e JOIN explanation_reviews r ON r.job_id = e.job_id
         WHERE e.exam_id = $1 AND e.line = $2
         ORDER BY r.reviewed_at DESC, r.job_id DESC LIMIT 1",
        target.exam_id,
        target.line
    )
    .fetch_optional(connection)
    .await?;
    Ok(row
        .filter(|row| row.unused && row.reason.as_deref() == Some("not_needed"))
        .map(|row| Existing::NotNeeded {
            job_id: row.job_id,
            comment: row.comment.unwrap_or_default(),
        }))
}

/// What `target`'s line has that a new draft of `seen` would clash with:
/// a waiting draft, a current approved text, or the teacher's "not worth
/// explaining", in that order; `None` when a draft may be written.
///
/// # Errors
///
/// Fails when the database fails or holds a value it cannot read.
pub async fn existing(
    connection: &mut PgConnection,
    target: &Target,
    seen: &Basis,
) -> Result<Option<Existing>, db::Error> {
    if let Some(found) = waiting(connection, target).await? {
        return Ok(Some(found));
    }
    if let Some(found) = approved(connection, target, seen).await? {
        return Ok(Some(found));
    }
    Ok(not_needed(connection, target).await?)
}

/// A draft written outside the queue.
#[derive(Debug, Clone, Copy)]
pub struct Written<'a> {
    /// What it explains.
    pub basis: &'a Basis,
    /// The texts, checked within `length`'s limit.
    pub texts: &'a Texts,
    /// The length it was written for.
    pub length: Length,
    /// The model that wrote it.
    pub model_id: &'a str,
    /// Who asked for it: Claude Code's own account.
    pub asked_by: i64,
}

/// Stores `written` on `target` as an `item.explain` job already done by
/// Claude Code, its model in an `ai_calls` row (no tokens, which Claude
/// Code cannot see, and no latency: the app made no call); the job's id.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn store(
    connection: &mut PgConnection,
    target: &Target,
    written: Written<'_>,
) -> Result<i64, db::Error> {
    let input = json!({
        "written_by": "propose_explanation",
        "place": target.place,
        "length": written.length,
        "most_words": written.length.target(),
    });
    let job = sqlx::query_scalar!(
        "INSERT INTO ai_jobs (kind, input, status, provider, claimed_at, result, finished_at)
         VALUES ($1, $2, 'done', 'claude_code', clock_timestamp(), $3, clock_timestamp())
         RETURNING id",
        KIND,
        input,
        serde_json::to_value(written.texts)?
    )
    .fetch_one(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO ai_calls (job_id, provider, model_id, latency_ms, outcome)
         VALUES ($1, 'claude_code', $2, 0, 'done')",
        job,
        written.model_id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO explanation_jobs
             (job_id, exam_id, item_id, line, basis, length, language, asked_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        job,
        target.exam_id,
        target.item_id,
        target.line,
        serde_json::to_value(written.basis)?,
        written.length.as_str(),
        target.language.as_str(),
        written.asked_by
    )
    .execute(connection)
    .await?;
    Ok(job)
}

/// What withdrawing a draft did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withdrawal {
    /// It left the teacher's queue.
    Withdrawn,
    /// A teacher marked it already: it stays.
    Marked,
    /// It was withdrawn before.
    AlreadyWithdrawn,
    /// No draft has that job.
    Unknown,
}

/// Withdraws draft `job` unless a teacher marked it. Its row is held
/// first, as the teacher's mark holds it, so the two never cross.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn withdraw(connection: &mut PgConnection, job: i64) -> Result<Withdrawal, sqlx::Error> {
    let Some(withdrawn) = sqlx::query_scalar!(
        r#"SELECT withdrawn_at IS NOT NULL AS "withdrawn!" FROM explanation_jobs
           WHERE job_id = $1 FOR UPDATE"#,
        job
    )
    .fetch_optional(&mut *connection)
    .await?
    else {
        return Ok(Withdrawal::Unknown);
    };
    if withdrawn {
        return Ok(Withdrawal::AlreadyWithdrawn);
    }
    let marked = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM explanation_reviews WHERE job_id = $1) AS "marked!""#,
        job
    )
    .fetch_one(&mut *connection)
    .await?;
    if marked {
        return Ok(Withdrawal::Marked);
    }
    sqlx::query!(
        "UPDATE explanation_jobs SET withdrawn_at = now() WHERE job_id = $1",
        job
    )
    .execute(connection)
    .await?;
    Ok(Withdrawal::Withdrawn)
}
