//! Integration test: the migrations applied to an empty database
//! ([`test_database`]) and the health check against it.

#[allow(dead_code, reason = "this test starts from an empty database only")]
mod test_database;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use server::{AppState, db, flashcards::Config, router};
use test_database::TestDatabase;
use tower::ServiceExt;

#[tokio::test]
async fn migrations_apply_and_health_reaches_the_database() -> Result<(), db::Error> {
    let database = TestDatabase::empty().await?;

    db::migrate(database.pool()).await?;
    // A second run finds nothing new: start-up migrates on every launch.
    db::migrate(database.pool()).await?;
    let applied: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(database.pool())
            .await?;
    assert_eq!(
        applied,
        vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40
        ]
    );

    let state = AppState::new(
        database.pool().clone(),
        Config::default(),
        std::path::PathBuf::new(),
    )?;
    let response = router(state)
        .oneshot(Request::get("/health").body(Body::empty())?)
        .await?;
    assert_eq!(response.status(), StatusCode::OK);

    database.stop().await
}
