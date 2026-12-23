//! Integration test: a throwaway embedded Postgres, the migrations and the
//! health check against it.

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use server::{AppState, db, flashcards::Config, router};
use tower::ServiceExt;

#[tokio::test]
async fn migrations_apply_and_health_reaches_the_database() -> Result<(), db::Error> {
    let database = db::Database::temporary().await?;

    db::migrate(database.pool()).await?;
    // A second run finds nothing new: start-up migrates on every launch.
    db::migrate(database.pool()).await?;
    let applied: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(database.pool())
            .await?;
    assert_eq!(
        applied,
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]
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
