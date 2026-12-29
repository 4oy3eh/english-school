//! `devices`: every browser the attempt reviewed was taken on, by the id
//! the browser keeps in its storage: its screen and model, its page loads,
//! its User-Agents, and the other attempts (of any test) taken on the same
//! browser (`report_devices` of `review.py`, narrowed to one attempt). A
//! browser records its screen once (`device_info`), on the first page load
//! with its id, which may be in another attempt: joined by the id, each
//! attempt still shows its device.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use sqlx::PgConnection;

use super::clock::screen_text;

/// Characters of a device id shown.
const DEVICE_CHARS: usize = 12;

/// Characters of a User-Agent shown.
const AGENT_CHARS: usize = 110;

/// A `page_load` or `device_info` event of a browser the attempt used,
/// from any attempt.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its attempt.
    pub attempt_id: i64,
    /// That attempt's test.
    pub test_id: i64,
    /// That attempt's student.
    pub username: String,
    /// `page_load` or `device_info`.
    pub kind: String,
    /// The browser's id.
    pub device: String,
    /// A page load: the User-Agent.
    pub user_agent: Option<String>,
    /// A device's info: its model.
    pub model: Option<String>,
    /// A device's info: width, height in CSS pixels and pixel ratio in
    /// percent.
    pub screen: Option<Size>,
}

/// One browser of the attempt.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Browser {
    /// The browser's id, its first 12 characters.
    pub device: String,
    /// Its screen and model, `412x915 @2.63 Pixel 7`, or `no device info`.
    pub screen: String,
    /// Page loads of the attempt reviewed on it.
    pub page_loads: usize,
    /// Every User-Agent it sent, in any attempt, cut at 110 characters.
    pub agents: Vec<String>,
    /// The other attempts taken on it: a shared phone or computer, or a
    /// second account.
    pub other_attempts: Vec<Other>,
}

/// Another attempt on the same browser.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Other {
    /// The attempt.
    pub attempt_id: i64,
    /// Its test.
    pub test_id: i64,
    /// Its student.
    pub username: String,
    /// Its page loads on the browser.
    pub page_loads: usize,
}

/// The page loads and device infos of every browser attempt `attempt` was
/// taken on, from every attempt, in the order received.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn load(connection: &mut PgConnection, attempt: i64) -> Result<Vec<Row>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"WITH mine AS (
               SELECT DISTINCT device FROM integrity_events
               WHERE attempt_id = $1 AND device IS NOT NULL
           )
           SELECT e.attempt_id, a.assignment_id AS test_id, u.username, e.kind,
                  e.device AS "device!", e.user_agent, e.model,
                  e.screen_w, e.screen_h, e.dpr_pct
           FROM integrity_events e
           JOIN mine m ON m.device = e.device
           JOIN exam_attempts a ON a.id = e.attempt_id
           JOIN users u ON u.id = a.student_id
           WHERE e.kind IN ('page_load', 'device_info')
           ORDER BY e.received_at, e.id"#,
        attempt
    )
    .fetch_all(connection)
    .await?;
    Ok((rows.into_iter())
        .map(|row| Row {
            attempt_id: row.attempt_id,
            test_id: row.test_id,
            username: row.username,
            kind: row.kind,
            device: row.device,
            user_agent: row.user_agent,
            model: row.model,
            screen: (row.screen_w.zip(row.screen_h))
                .zip(row.dpr_pct)
                .map(|((width, height), ratio)| (width, height, ratio)),
        })
        .collect())
}

/// A screen: width, height in CSS pixels, pixel ratio in percent.
type Size = (i32, i32, i16);

/// What one browser gathered while reading the rows.
#[derive(Default)]
struct Gathered {
    /// The order it first came in.
    first: usize,
    /// Its last device info: the screen and the model.
    info: Option<(Option<Size>, Option<String>)>,
    /// Its User-Agents, each once, in order.
    agents: Vec<String>,
    /// Page loads by attempt, with the attempt's test and student.
    loads: BTreeMap<i64, (i64, String, usize)>,
}

/// The browsers of attempt `attempt` from the rows `rows`, in the order
/// first used.
#[must_use]
pub fn report(attempt: i64, rows: &[Row]) -> Vec<Browser> {
    let mut browsers: BTreeMap<&str, Gathered> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let gathered = browsers
            .entry(row.device.as_str())
            .or_insert_with(|| Gathered {
                first: index,
                ..Gathered::default()
            });
        let of_attempt = (gathered.loads)
            .entry(row.attempt_id)
            .or_insert_with(|| (row.test_id, row.username.clone(), 0));
        if row.kind == "device_info" {
            gathered.info = Some((row.screen, row.model.clone()));
            continue;
        }
        of_attempt.2 += 1;
        let agent: String = (row.user_agent.as_deref().unwrap_or_default())
            .chars()
            .take(AGENT_CHARS)
            .collect();
        if !agent.is_empty() && !gathered.agents.contains(&agent) {
            gathered.agents.push(agent);
        }
    }
    let mut found: Vec<(usize, Browser)> = (browsers.into_iter())
        .map(|(device, gathered)| (gathered.first, browser(attempt, device, gathered)))
        .collect();
    found.sort_by_key(|(first, _)| *first);
    found.into_iter().map(|(_, browser)| browser).collect()
}

/// One browser in words.
fn browser(attempt: i64, device: &str, gathered: Gathered) -> Browser {
    let (screen, model) = gathered.info.unwrap_or_default();
    let page_loads = gathered.loads.get(&attempt).map_or(0, |found| found.2);
    let other_attempts = (gathered.loads.into_iter())
        .filter(|(other, _)| *other != attempt)
        .map(|(attempt_id, (test_id, username, page_loads))| Other {
            attempt_id,
            test_id,
            username,
            page_loads,
        })
        .collect();
    Browser {
        device: device.chars().take(DEVICE_CHARS).collect(),
        screen: screen_text(screen, model.as_deref()),
        page_loads,
        agents: gathered.agents,
        other_attempts,
    }
}
