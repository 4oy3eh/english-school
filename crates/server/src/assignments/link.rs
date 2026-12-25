//! A test's link (owner, 2026-12-25): `winter-2026/a2-0900-green-apple`.
//! It reads well and cannot be guessed: the season of the test's window,
//! the teacher's readable name and two English words drawn at random from
//! our own list (`words.txt`), about 1.5 million pairs per name. The words
//! are the secret; [`crate::link_throttle`] stops anyone trying them all.
//!
//! A test in a window gets its link when it is saved, and keeps it when its
//! window moves; a new name, or the teacher's "New link", draws new words
//! (and takes the season of the window then). An on-site test has none.

use std::sync::LazyLock;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{TAG, internal_error};
use crate::{
    AppState,
    auth::{AuthSession, Role},
    db,
    exams::content::{Level, from_text},
    login,
};

/// Longest readable name, in characters.
pub const MAX_NAME: usize = 30;

/// How many times new words are drawn when the link is taken already.
const DRAWS: usize = 20;

/// The words of the list, in its order.
static WORDS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    include_str!("words.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
});

/// The routes of the links, with their OpenAPI operations.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(new_link))
}

/// The season of a window that opens in `month` (1–12) of `year`, as the
/// link's first part: December, January and February are the winter of the
/// December's year (`winter-2026` from December 2026 to February 2027),
/// March to May spring, June to August summer, September to November
/// autumn.
#[must_use]
pub fn season(year: i32, month: u32) -> String {
    match month {
        12 => format!("winter-{year}"),
        1 | 2 => format!("winter-{}", year.saturating_sub(1)),
        3..=5 => format!("spring-{year}"),
        6..=8 => format!("summer-{year}"),
        _ => format!("autumn-{year}"),
    }
}

/// The readable name of a test of an exam at `level` when the teacher gives
/// none: the level in short form.
#[must_use]
pub const fn level_name(level: Level) -> &'static str {
    match level {
        Level::PreA1Starters => "pre-a1",
        Level::A1Movers => "a1",
        Level::A2Flyers | Level::A2Key => "a2",
        Level::B1Preliminary => "b1",
        Level::B2First => "b2",
        Level::C1Advanced => "c1",
        Level::C2Proficiency => "c2",
        Level::Iq => "iq",
    }
}

/// `text` as a readable name, in lower case: latin letters and digits in
/// groups joined by single dashes, at most [`MAX_NAME`] characters (`a2-0900`,
/// `b2-1`); `None` otherwise.
#[must_use]
pub fn readable_name(text: &str) -> Option<String> {
    let name = text.trim().to_ascii_lowercase();
    let groups_valid = name.split('-').all(|group| {
        !group.is_empty()
            && group
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    });
    (groups_valid && name.len() <= MAX_NAME).then_some(name)
}

/// The link of `season` and `name` with the two words.
#[must_use]
pub fn link_of(season: &str, name: &str, words: [&str; 2]) -> String {
    let [first, second] = words;
    format!("{season}/{name}-{first}-{second}")
}

/// The words of the list.
#[must_use]
pub fn words() -> &'static [&'static str] {
    &WORDS
}

/// Two different words of the list, drawn with the operating system's
/// random numbers.
///
/// # Errors
///
/// Fails when the operating system gives no random numbers.
pub fn two_words() -> Result<[&'static str; 2], getrandom::Error> {
    let words = words();
    let first = random_below(words.len())?;
    // A second index from the others: no word twice.
    let mut second = random_below(words.len().saturating_sub(1))?;
    if second >= first {
        second += 1;
    }
    Ok([
        words.get(first).copied().unwrap_or_default(),
        words.get(second).copied().unwrap_or_default(),
    ])
}

/// A random number from 0 to below `bound` (at most `u32::MAX`), every one
/// equally likely: draws that would favour the small numbers are thrown
/// away.
fn random_below(bound: usize) -> Result<usize, getrandom::Error> {
    let bound = u32::try_from(bound).unwrap_or(u32::MAX).max(1);
    // The largest multiple of `bound` that fits: draws from it up are
    // thrown away.
    let limit = u32::MAX - u32::MAX % bound;
    loop {
        let drawn = getrandom::u32()?;
        if drawn < limit {
            return Ok(usize::try_from(drawn % bound).unwrap_or_default());
        }
    }
}

/// Gives test `id` a link with readable `name` and new words, in the
/// season its window opens in (UTC); returns it. The test must be in a
/// window.
///
/// # Errors
///
/// Fails when the test has no window, the database fails, or every draw
/// gave a link that is taken.
pub async fn give_link(
    connection: &mut PgConnection,
    id: i64,
    name: &str,
) -> Result<String, db::Error> {
    let opens = sqlx::query!(
        r#"SELECT extract(year FROM opens_at AT TIME ZONE 'UTC')::int AS "year!",
                  extract(month FROM opens_at AT TIME ZONE 'UTC')::int AS "month!"
           FROM assignments WHERE id = $1 AND opens_at IS NOT NULL"#,
        id
    )
    .fetch_one(&mut *connection)
    .await?;
    let season = season(opens.year, u32::try_from(opens.month)?);
    for _ in 0..DRAWS {
        let link = link_of(&season, name, two_words()?);
        let written = sqlx::query!(
            "UPDATE assignments SET link = $2, link_name = $3
             WHERE id = $1 AND NOT EXISTS (SELECT 1 FROM assignments WHERE link = $2)",
            id,
            link,
            name
        )
        .execute(&mut *connection)
        .await?;
        if written.rows_affected() == 1 {
            return Ok(link);
        }
    }
    Err(format!("no free link for test {id} after {DRAWS} draws").into())
}

/// Gives every test in a window that has no link one with its exam's level
/// as the name: the tests saved before links existed. Runs when the server
/// starts; returns how many it gave.
///
/// # Errors
///
/// Fails when the database fails.
pub async fn give_missing_links(pool: &PgPool) -> Result<usize, db::Error> {
    let mut connection = pool.acquire().await?;
    let missing = sqlx::query!(
        r#"SELECT a.id, v.level AS "level!"
           FROM assignments a
           CROSS JOIN LATERAL (
               SELECT level FROM exam_versions WHERE exam_id = a.exam_id
               ORDER BY state = 'published' DESC, number DESC LIMIT 1) v
           WHERE a.kind = 'window' AND a.link IS NULL
           ORDER BY a.id"#
    )
    .fetch_all(&mut *connection)
    .await?;
    for test in &missing {
        let level: Level = from_text(&test.level)?;
        let link = give_link(&mut connection, test.id, level_name(level)).await?;
        tracing::info!(assignment = test.id, link, "test link made");
    }
    Ok(missing.len())
}

/// A test's link.
#[derive(Serialize, ToSchema)]
struct NewLink {
    /// The link's path without the leading slash, such as
    /// `winter-2026/a2-0900-green-apple`.
    link: String,
}

/// Draws new words for the link of a test in a window, keeping its name:
/// the old link stops working.
#[utoipa::path(
    post,
    path = "/api/assignments/{id}/link",
    tag = TAG,
    params(("id" = i64, Path, description = "Test id")),
    responses(
        (status = OK, description = "The test's new link", body = NewLink),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a teacher"),
        (status = NOT_FOUND, description = "No such test in a window"),
    ),
)]
async fn new_link(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<NewLink>, StatusCode> {
    let teacher = login::require(&auth, Role::Teacher).await?;
    let failed = |error: db::Error| internal_error("draw a new link", &*error);
    let mut transaction = state
        .pool
        .begin()
        .await
        .map_err(|error| failed(error.into()))?;
    let name = sqlx::query_scalar!(
        r#"SELECT link_name AS "name!" FROM assignments
           WHERE id = $1 AND kind = 'window' AND link_name IS NOT NULL FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| failed(error.into()))?
    .ok_or(StatusCode::NOT_FOUND)?;
    let link = give_link(&mut transaction, id, &name)
        .await
        .map_err(failed)?;
    transaction
        .commit()
        .await
        .map_err(|error| failed(error.into()))?;
    tracing::info!(
        assignment = id,
        teacher = teacher.id,
        link,
        "test link renewed"
    );
    Ok(Json(NewLink { link }))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{MAX_NAME, link_of, readable_name, season, two_words, words};

    #[test]
    fn the_season_is_of_the_month_the_window_opens_in() {
        assert_eq!(season(2026, 12), "winter-2026");
        assert_eq!(season(2027, 1), "winter-2026");
        assert_eq!(season(2027, 2), "winter-2026");
        assert_eq!(season(2027, 3), "spring-2027");
        assert_eq!(season(2027, 5), "spring-2027");
        assert_eq!(season(2027, 6), "summer-2027");
        assert_eq!(season(2027, 8), "summer-2027");
        assert_eq!(season(2027, 9), "autumn-2027");
        assert_eq!(season(2027, 11), "autumn-2027");
    }

    #[test]
    fn a_readable_name_is_lower_case_letters_and_digits_joined_by_dashes() {
        assert_eq!(readable_name(" A2-0900 ").as_deref(), Some("a2-0900"));
        assert_eq!(readable_name("a1-movers-1").as_deref(), Some("a1-movers-1"));
        for wrong in [
            "",
            "-a2",
            "a2-",
            "a2--1",
            "a2 0900",
            "a2_1",
            "привет",
            "a2/1",
        ] {
            assert_eq!(readable_name(wrong), None, "{wrong:?}");
        }
        assert!(readable_name(&"a".repeat(MAX_NAME)).is_some());
        assert_eq!(readable_name(&"a".repeat(MAX_NAME + 1)), None);
    }

    #[test]
    fn a_link_is_the_season_then_the_name_and_the_words() {
        assert_eq!(
            link_of("winter-2026", "a2-0900", ["green", "apple"]),
            "winter-2026/a2-0900-green-apple"
        );
    }

    #[test]
    fn the_list_has_a_thousand_short_simple_words_each_once() {
        let list = words();
        assert!(list.len() >= 1000, "{} words", list.len());
        let unique: HashSet<&&str> = list.iter().collect();
        assert_eq!(unique.len(), list.len(), "a word is listed twice");
        for word in list {
            assert!(
                (3..=7).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_lowercase()),
                "{word:?}"
            );
        }
    }

    #[test]
    fn the_two_words_differ_and_come_from_the_list() -> Result<(), getrandom::Error> {
        let mut seen = HashSet::new();
        for _ in 0..200 {
            let [first, second] = two_words()?;
            assert_ne!(first, second);
            assert!(words().contains(&first) && words().contains(&second));
            seen.insert(first);
        }
        assert!(
            seen.len() > 100,
            "the draws repeat: {} different",
            seen.len()
        );
        Ok(())
    }
}
