//! Login: accounts in the `users` table, Argon2id password hashes, sessions in
//! Postgres (`tower-sessions`), and the login state per request (`axum-login`).
//!
//! There is no sign-up: [`create_user`] backs `server create-user`. A
//! student may be created without a password and pick their name from a
//! test's list, setting the password then ([`claim_student`], step 5.1i).

use std::{fmt, sync::LazyLock};

use axum_login::{AuthUser, AuthnBackend, UserId};
use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use utoipa::ToSchema;

/// Shortest password [`create_user`] accepts (NIST SP 800-63B minimum).
pub const MIN_PASSWORD_LEN: usize = 8;

/// Hash checked when the username is unknown, so that a wrong username takes
/// as long as a wrong password and does not reveal which accounts exist.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| password_auth::generate_hash("no account has this password"));

/// What a user may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Creates content, runs lessons and exams.
    Teacher,
    /// Studies: flashcards, homework, lessons.
    Student,
}

impl Role {
    /// The value stored in `users.role`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Teacher => "teacher",
            Self::Student => "student",
        }
    }

    /// Parses a stored or typed role; `None` for anything else.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "teacher" => Some(Self::Teacher),
            "student" => Some(Self::Student),
            _ => None,
        }
    }
}

/// A logged-in account.
#[derive(Clone)]
pub struct User {
    /// Primary key in `users`.
    pub id: i64,
    /// Login name as it was created.
    pub username: String,
    /// What the user may do.
    pub role: Role,
    password_hash: String,
}

impl fmt::Debug for User {
    // The password hash stays out of logs.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("User")
            .field("id", &self.id)
            .field("username", &self.username)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl AuthUser for User {
    type Id = i64;

    fn id(&self) -> Self::Id {
        self.id
    }

    /// The password hash: changing the password ends every open session.
    fn session_auth_hash(&self) -> &[u8] {
        self.password_hash.as_bytes()
    }
}

/// Username and password from the login form.
#[derive(Clone, Deserialize, ToSchema)]
pub struct Credentials {
    /// Login name, compared without regard to case.
    pub username: String,
    /// Password in plain text, checked against the stored hash.
    pub password: String,
}

/// Failure of the login backend.
#[derive(Debug)]
pub enum Error {
    /// The database query failed.
    Database(sqlx::Error),
    /// The password hashing task did not finish.
    Hashing(tokio::task::JoinError),
    /// A stored role is neither `teacher` nor `student`.
    UnknownRole(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database: {error}"),
            Self::Hashing(error) => write!(formatter, "password hashing: {error}"),
            Self::UnknownRole(role) => write!(formatter, "unknown role in the database: {role}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::Hashing(error) => Some(error),
            Self::UnknownRole(_) => None,
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// Login backend: finds users in Postgres and checks their passwords.
#[derive(Clone)]
pub struct Backend {
    pool: PgPool,
}

impl Backend {
    /// A backend over the application database.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Session layer type of [`Backend`], as handlers extract it.
pub type AuthSession = axum_login::AuthSession<Backend>;

impl AuthnBackend for Backend {
    type User = User;
    type Credentials = Credentials;
    type Error = Error;

    async fn authenticate(&self, credentials: Credentials) -> Result<Option<User>, Error> {
        let row = sqlx::query!(
            "SELECT id, username, password_hash, role FROM users WHERE lower(username) = lower($1)",
            credentials.username
        )
        .fetch_optional(&self.pool)
        .await?;
        // A student who has not picked their name yet has no password: no
        // password logs them in, and the dummy hash keeps the timing.
        let user = row
            .map(|row| user_from_row(row.id, row.username, row.password_hash, &row.role))
            .transpose()?
            .flatten();
        let hash = user
            .as_ref()
            .map_or_else(|| DUMMY_HASH.clone(), |user| user.password_hash.clone());
        // Argon2 takes tens of milliseconds of CPU: keep it off the async workers.
        let verified = tokio::task::spawn_blocking(move || {
            password_auth::verify_password(credentials.password, &hash).is_ok()
        })
        .await
        .map_err(Error::Hashing)?;
        Ok(user.filter(|_| verified))
    }

    async fn get_user(&self, user_id: &UserId<Self>) -> Result<Option<User>, Error> {
        let row = sqlx::query!(
            "SELECT id, username, password_hash, role FROM users WHERE id = $1",
            user_id
        )
        .fetch_optional(&self.pool)
        .await?;
        // A freed name has no password, so its sessions end.
        Ok(row
            .map(|row| user_from_row(row.id, row.username, row.password_hash, &row.role))
            .transpose()?
            .flatten())
    }
}

/// Builds a [`User`] from the columns of `users`; `None` for an account
/// without a password, which cannot be logged in: an unclaimed student, or
/// Claude Code's own account, whose role is no [`Role`].
fn user_from_row(
    id: i64,
    username: String,
    password_hash: Option<String>,
    role: &str,
) -> Result<Option<User>, Error> {
    let Some(password_hash) = password_hash else {
        return Ok(None);
    };
    let role = Role::parse(role).ok_or_else(|| Error::UnknownRole(role.to_owned()))?;
    Ok(Some(User {
        id,
        username,
        role,
        password_hash,
    }))
}

/// Why [`create_user`] refused or failed.
#[derive(Debug)]
pub enum CreateUserError {
    /// The username is empty.
    EmptyUsername,
    /// The password is shorter than [`MIN_PASSWORD_LEN`] characters.
    PasswordTooShort,
    /// Another account already has this username (case ignored).
    UsernameTaken,
    /// The login backend failed.
    Backend(Error),
}

impl fmt::Display for CreateUserError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyUsername => formatter.write_str("the username is empty"),
            Self::PasswordTooShort => write!(
                formatter,
                "the password must have at least {MIN_PASSWORD_LEN} characters"
            ),
            Self::UsernameTaken => formatter.write_str("this username is taken"),
            Self::Backend(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for CreateUserError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend(error) => Some(error),
            _ => None,
        }
    }
}

/// Creates an account and returns its id.
///
/// # Errors
///
/// Refuses an empty username, a password shorter than [`MIN_PASSWORD_LEN`]
/// and a username that exists already; fails when the database does.
pub async fn create_user(
    pool: &PgPool,
    username: &str,
    password: String,
    role: Role,
) -> Result<i64, CreateUserError> {
    let hash = hash_password(password).await?;
    insert_user(pool, username, Some(hash), role).await
}

/// Creates a student account without a password, to be claimed from a
/// test's list of names ([`claim_student`]), and returns its id.
///
/// # Errors
///
/// Refuses an empty username and one that exists already; fails when the
/// database does.
pub async fn create_unclaimed_student(
    executor: impl PgExecutor<'_>,
    username: &str,
) -> Result<i64, CreateUserError> {
    insert_user(executor, username, None, Role::Student).await
}

/// Inserts an account with the given hash, or none, and returns its id.
async fn insert_user(
    executor: impl PgExecutor<'_>,
    username: &str,
    hash: Option<String>,
    role: Role,
) -> Result<i64, CreateUserError> {
    if username.trim().is_empty() {
        return Err(CreateUserError::EmptyUsername);
    }
    let inserted = sqlx::query_scalar!(
        "INSERT INTO users (username, password_hash, role) VALUES ($1, $2, $3) RETURNING id",
        username.trim(),
        hash,
        role.as_str()
    )
    .fetch_one(executor)
    .await;
    match inserted {
        Ok(id) => Ok(id),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            Err(CreateUserError::UsernameTaken)
        }
        Err(error) => Err(CreateUserError::Backend(Error::Database(error))),
    }
}

/// Gives the student `student_id` a new password and returns their
/// username; `None` when no student has this id. Changing the password ends
/// every session of the account (see [`User::session_auth_hash`]).
///
/// # Errors
///
/// Refuses a password shorter than [`MIN_PASSWORD_LEN`]; fails when the
/// database does.
pub async fn set_student_password(
    pool: &PgPool,
    student_id: i64,
    password: String,
) -> Result<Option<String>, CreateUserError> {
    let hash = hash_password(password).await?;
    sqlx::query_scalar!(
        "UPDATE users SET password_hash = $2 WHERE id = $1 AND role = 'student' RETURNING username",
        student_id,
        hash
    )
    .fetch_optional(pool)
    .await
    .map_err(|error| CreateUserError::Backend(Error::Database(error)))
}

/// Sets the first password of the student `student_id`, who picked their
/// name from a test's list, and returns them logged-in-ready; `None` when no
/// student has this id or the name is taken (has a password) already. The
/// check and the update are one statement, so two students picking the
/// same name at once cannot both get it.
///
/// # Errors
///
/// Refuses a password shorter than [`MIN_PASSWORD_LEN`]; fails when the
/// database does.
pub async fn claim_student(
    pool: &PgPool,
    student_id: i64,
    password: String,
) -> Result<Option<User>, CreateUserError> {
    let hash = hash_password(password).await?;
    let row = sqlx::query!(
        "UPDATE users SET password_hash = $2
         WHERE id = $1 AND role = 'student' AND password_hash IS NULL
         RETURNING id, username, password_hash, role",
        student_id,
        hash
    )
    .fetch_optional(pool)
    .await
    .map_err(|error| CreateUserError::Backend(Error::Database(error)))?;
    let user = row
        .map(|row| user_from_row(row.id, row.username, row.password_hash, &row.role))
        .transpose()
        .map_err(CreateUserError::Backend)?;
    Ok(user.flatten())
}

/// Frees the name of the student `student_id`: the password goes, their
/// sessions end and the name may be picked again from a test's list.
/// Returns their username; `None` when no student has this id.
///
/// # Errors
///
/// Fails when the database does.
pub async fn free_student_name(
    executor: impl PgExecutor<'_>,
    student_id: i64,
) -> Result<Option<String>, Error> {
    Ok(sqlx::query_scalar!(
        "UPDATE users SET password_hash = NULL WHERE id = $1 AND role = 'student' RETURNING username",
        student_id
    )
    .fetch_optional(executor)
    .await?)
}

/// The Argon2id hash of a new password, computed off the async workers.
async fn hash_password(password: String) -> Result<String, CreateUserError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(CreateUserError::PasswordTooShort);
    }
    tokio::task::spawn_blocking(move || password_auth::generate_hash(password))
        .await
        .map_err(|error| CreateUserError::Backend(Error::Hashing(error)))
}
