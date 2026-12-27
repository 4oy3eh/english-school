//! Shared by the integration tests: a database of its own
//! ([`test_database`]) with a teacher and two students, an assets directory of its own, and requests sent to the
//! router as a browser would, carrying the session cookie by hand.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use server::{
    AppState,
    ai::Ai,
    auth::{self, Role},
    db,
    flashcards::Config,
    network::Network,
    router,
};
use tower::ServiceExt;

#[path = "../test_database/mod.rs"]
pub mod test_database;

use test_database::TestDatabase;

/// Password of every test account.
pub const PASSWORD: &str = "correct horse battery";

/// The worker token of every test app: what the AI skill and the MCP
/// client sign in with.
#[allow(dead_code, reason = "read by the MCP tests, not by every test binary")]
pub const WORKER_TOKEN: &str = "test-worker-token";

/// Numbers the assets directories of the apps of one test binary.
static NEXT_APP: AtomicUsize = AtomicUsize::new(0);

/// A migrated database of its own with the users `teacher`, `student` and
/// `other` (a student), and the router over it.
pub struct App {
    /// The database.
    pub database: TestDatabase,
    /// The application router.
    pub router: Router,
    /// Id of `teacher`.
    #[allow(
        dead_code,
        reason = "read by the flashcard, lesson and exam tests, not by every test binary"
    )]
    pub teacher_id: i64,
    /// Id of `student`.
    // Every test binary compiles this module; some never read it.
    #[allow(
        dead_code,
        reason = "read by the flashcard, lesson and exam tests, not by every test binary"
    )]
    pub student_id: i64,
    /// Exam files of this app, removed by [`App::stop`].
    pub assets_dir: PathBuf,
}

impl App {
    /// Starts the database, creates the users and builds the router.
    #[allow(
        dead_code,
        reason = "the network tests start with a switch of their own, not with this"
    )]
    pub async fn start() -> Result<Self, db::Error> {
        Self::start_with_network(Network::default()).await
    }

    /// [`App::start`] with the classroom network switch `network`.
    pub async fn start_with_network(network: Network) -> Result<Self, db::Error> {
        Self::start_on(TestDatabase::migrated().await?, network).await
    }

    /// [`App::start_with_network`] on the migrated `database`.
    pub async fn start_on(database: TestDatabase, network: Network) -> Result<Self, db::Error> {
        let ai = Ai {
            providers: Vec::new(),
            worker_token: WORKER_TOKEN.to_owned(),
        };
        Self::start_with(database, network, ai).await
    }

    /// [`App::start`] with the AI providers and worker token of `ai`.
    #[allow(dead_code, reason = "only the AI tests start with providers")]
    pub async fn start_with_ai(ai: Ai) -> Result<Self, db::Error> {
        Self::start_with(TestDatabase::migrated().await?, Network::default(), ai).await
    }

    /// Starts the app on `database` with the network switch `network` and
    /// the AI of `ai`.
    async fn start_with(
        database: TestDatabase,
        network: Network,
        ai: Ai,
    ) -> Result<Self, db::Error> {
        let pool = database.pool();
        let teacher_id =
            auth::create_user(pool, "teacher", PASSWORD.to_owned(), Role::Teacher).await?;
        let student_id =
            auth::create_user(pool, "student", PASSWORD.to_owned(), Role::Student).await?;
        auth::create_user(pool, "other", PASSWORD.to_owned(), Role::Student).await?;
        let assets_dir = std::env::temp_dir().join(format!(
            "english-school-test-{}-{}",
            std::process::id(),
            NEXT_APP.fetch_add(1, Ordering::Relaxed)
        ));
        let mut state = AppState::new(pool.clone(), Config::default(), assets_dir.clone())?;
        state.network = Arc::new(network);
        state.ai = Arc::new(ai);
        let router = router(state);
        Ok(Self {
            database,
            router,
            teacher_id,
            student_id,
            assets_dir,
        })
    }

    /// Logs `username` in and returns the session cookie.
    pub async fn login(&self, username: &str) -> Result<String, db::Error> {
        let body = json!({ "username": username, "password": PASSWORD });
        let (status, _, cookie) = self.call("POST", "/api/login", None, Some(body)).await?;
        assert_eq!(status, StatusCode::NO_CONTENT);
        cookie.ok_or_else(|| "no session cookie".into())
    }

    /// Sends a request with an optional cookie and JSON body; returns the
    /// status, the JSON body (`Null` when empty) and a new session cookie.
    pub async fn call(
        &self,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Result<(StatusCode, Value, Option<String>), db::Error> {
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some(body) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))?,
            None => request.body(Body::empty())?,
        };
        let response = self.send(request).await?;
        let status = response.status();
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .map(str::to_owned);
        let bytes = to_bytes(response.into_body(), 1 << 20).await?;
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok((status, json, cookie))
    }

    /// Removes the assets directory and the database, reporting their
    /// errors; every test ends with it.
    pub async fn stop(self) -> Result<(), db::Error> {
        match std::fs::remove_dir_all(&self.assets_dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.database.stop().await
    }

    /// Sends any request and returns the response as it is.
    pub async fn send(&self, request: Request<Body>) -> Result<Response, db::Error> {
        Ok(self.router.clone().oneshot(request).await?)
    }
}
