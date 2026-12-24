//! The WebSocket of a lesson room: the upgrade checks the session cookie,
//! the page's origin and the membership; the connection then sends the
//! client its view after every change and applies the client's messages.
//! The teacher of a mock exam also gets the students' progress, read at
//! most twice a second and again at the earliest deadline. Once a mock
//! exam's parts are checked, each view carries the attempts' answers to
//! them: everyone's for the teacher, a student's own for the student.

use std::{future, sync::Arc, time::Duration};

use axum::{
    extract::{
        Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header},
    response::Response,
};
use sqlx::PgPool;
use tokio::{
    sync::broadcast::error::RecvError,
    time::{Instant, sleep_until},
};

use super::{
    TAG,
    messages::{AnswerView, ClientMessage, ServerMessage},
    progress::{all_finished, progress, review_answers},
    room::{Applied, Change, LessonAnswer, Room},
    routes::any_user,
};
use crate::{AppState, auth::AuthSession, db};

/// Joins a lesson room. After the upgrade the server sends a
/// `ServerMessage` snapshot and the client sends `ClientMessage`s, both as
/// JSON text frames.
#[utoipa::path(
    get,
    path = "/api/lessons/{id}/ws",
    tag = TAG,
    params(("id" = i64, Path, description = "Lesson (room) id")),
    responses(
        (status = SWITCHING_PROTOCOLS, description = "WebSocket of the room: ServerMessage from the server, ClientMessage from the client"),
        (status = UNAUTHORIZED, description = "No session"),
        (status = FORBIDDEN, description = "Not a member of the room, or a page of another origin"),
        (status = NOT_FOUND, description = "No such open room"),
    ),
)]
pub(super) async fn connect(
    auth: AuthSession,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let user = any_user(&auth).await?;
    // Browsers send the cookie with a WebSocket from any site: only our own
    // pages may open one (cross-site WebSocket hijacking).
    if !same_origin(&headers) {
        return Err(StatusCode::FORBIDDEN);
    }
    let room = state.lessons.get(id).ok_or(StatusCode::NOT_FOUND)?;
    if !room.may_join(user.id) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(upgrade.on_upgrade(move |socket| run(socket, room, user.id, state)))
}

/// Whether the request has no `Origin` (not a browser) or one whose host
/// is the `Host` the request was sent to.
fn same_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    let origin_host = origin
        .to_str()
        .ok()
        .and_then(|origin| origin.split_once("://"))
        .map(|(_, rest)| rest);
    origin_host.is_some() && origin_host == host
}

/// Least time between two reads of the progress for one connection.
const PROGRESS_EVERY: Duration = Duration::from_millis(500);

/// Read the progress this long after a deadline, so the attempt reads as
/// stopped.
const AFTER_DEADLINE: Duration = Duration::from_millis(200);

/// When a connection sends its next view: at once, or later when the
/// progress was read a moment ago or a deadline comes.
struct Pacer {
    /// The on-site test, for the teacher of a mock exam; `None`: the view
    /// carries no progress and goes at once.
    test: Option<i64>,
    /// When the progress was last read.
    last_read: Option<Instant>,
    /// When to send a view without a change.
    wake_at: Option<Instant>,
}

impl Pacer {
    /// The pacer of `user_id`'s connection to `room`.
    fn new(room: &Room, user_id: i64) -> Self {
        Self {
            test: room.assignment_id.filter(|_| user_id == room.teacher.id),
            last_read: None,
            wake_at: None,
        }
    }

    /// Whether a view may go now; if not, a wake-up is set for it.
    fn may_send_now(&mut self) -> bool {
        let Some(ready) = self.last_read.filter(|_| self.test.is_some()) else {
            return true;
        };
        let ready = ready + PROGRESS_EVERY;
        if Instant::now() >= ready {
            return true;
        }
        self.wake_at = Some(self.wake_at.map_or(ready, |at| at.min(ready)));
        false
    }
}

/// Waits until `at`, or forever without it.
async fn wake(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => future::pending().await,
    }
}

/// Serves one connection until the client leaves or the lesson ends.
async fn run(mut socket: WebSocket, room: Arc<Room>, user_id: i64, state: AppState) {
    let mut changes = room.subscribe();
    let mut pacer = Pacer::new(&room, user_id);
    room.set_online(user_id, true);
    let mut open = send_view(&mut socket, &room, user_id, &state, &mut pacer).await;
    while open {
        open = tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => receive(&mut socket, &room, user_id, &state, text.as_str()).await,
                Some(Ok(Message::Close(_))) | None => false,
                Some(Ok(_)) => true,
                Some(Err(error)) => {
                    tracing::debug!(%error, lesson = room.id, user = user_id, "lesson connection failed");
                    false
                }
            },
            change = changes.recv() => match change {
                Ok(Change::Updated) | Err(RecvError::Lagged(_)) if pacer.may_send_now() => {
                    send_view(&mut socket, &room, user_id, &state, &mut pacer).await
                }
                Ok(Change::Updated) | Err(RecvError::Lagged(_)) => true,
                Ok(Change::Ended) | Err(RecvError::Closed) => {
                    send(&mut socket, &ServerMessage::Ended).await;
                    false
                }
            },
            () = wake(pacer.wake_at) => send_view(&mut socket, &room, user_id, &state, &mut pacer).await,
        };
    }
    room.set_online(user_id, false);
}

/// Sends `user_id` their view of the room, with the progress for the
/// teacher of a mock exam; `false` when the connection is gone.
async fn send_view(
    socket: &mut WebSocket,
    room: &Room,
    user_id: i64,
    state: &AppState,
    pacer: &mut Pacer,
) -> bool {
    let mut view = room.view(user_id);
    if let Some(test) = pacer.test {
        let students: Vec<i64> = room.students.iter().map(|student| student.id).collect();
        let read = match state.pool.acquire().await {
            Ok(mut connection) => progress(&mut connection, test, &students).await,
            Err(error) => Err(error.into()),
        };
        let now = Instant::now();
        pacer.last_read = Some(now);
        pacer.wake_at = match read {
            Ok((rows, until_deadline)) => {
                view.progress = rows;
                until_deadline.map(|until| now + until + AFTER_DEADLINE)
            }
            Err(error) => {
                tracing::error!(%error, lesson = room.id, "lesson: progress not read");
                Some(now + PROGRESS_EVERY)
            }
        };
    }
    if let Some(answers) = review(room, user_id, state).await {
        view.answers = answers;
    }
    send(socket, &ServerMessage::Snapshot { room: view }).await
}

/// The attempts' answers to the checked parts of a mock exam, as
/// `user_id` sees them: every student's for the teacher, their own for a
/// student; `None` before a check or in another lesson.
async fn review(room: &Room, user_id: i64, state: &AppState) -> Option<Vec<AnswerView>> {
    let test = room.assignment_id.filter(|_| room.has_checked())?;
    let only = (user_id != room.teacher.id).then_some(user_id);
    let items = room.checked_items();
    let read = match state.pool.acquire().await {
        Ok(mut connection) => review_answers(&mut connection, test, &items, only).await,
        Err(error) => Err(error.into()),
    };
    match read {
        Ok(answers) => Some(room.reviewed(answers)),
        Err(error) => {
            tracing::error!(%error, lesson = room.id, "lesson: answers to review not read");
            Some(Vec::new())
        }
    }
}

/// Why the teacher cannot check a mock exam's part yet: a student is still
/// answering or has minutes to start.
async fn check_refusal(room: &Room, user_id: i64, state: &AppState) -> Option<String> {
    let test = room.assignment_id.filter(|_| user_id == room.teacher.id)?;
    let finished = match state.pool.acquire().await {
        Ok(mut connection) => all_finished(&mut connection, test).await,
        Err(error) => Err(error.into()),
    };
    match finished {
        Ok(true) => None,
        Ok(false) => Some("Check the answers once every student has finished.".to_owned()),
        Err(error) => {
            tracing::error!(%error, lesson = room.id, "lesson: attempts not read for a check");
            Some("The attempts could not be read; try again.".to_owned())
        }
    }
}

/// Sends one message; `false` when the connection is gone.
async fn send(socket: &mut WebSocket, message: &ServerMessage) -> bool {
    let text = match serde_json::to_string(message) {
        Ok(text) => text,
        Err(error) => {
            tracing::error!(%error, "lesson: cannot serialize a message");
            return false;
        }
    };
    socket.send(Message::Text(text.into())).await.is_ok()
}

/// Applies a client's message; a refusal goes back to that client only.
/// Returns `false` when the connection is gone.
async fn receive(
    socket: &mut WebSocket,
    room: &Room,
    user_id: i64,
    state: &AppState,
    text: &str,
) -> bool {
    let refusal = match serde_json::from_str::<ClientMessage>(text) {
        Err(_) => Some("The message could not be read.".to_owned()),
        Ok(ClientMessage::Check) if room.assignment_id.is_some() => {
            match check_refusal(room, user_id, state).await {
                Some(reason) => Some(reason),
                None => room.apply(user_id, ClientMessage::Check).err(),
            }
        }
        Ok(message) => match room.apply(user_id, message) {
            Ok(Applied::Changed) => None,
            Ok(Applied::End) => {
                state.lessons.close(room.id);
                tracing::info!(lesson = room.id, "lesson ended");
                None
            }
            Ok(Applied::Check {
                section_id,
                answers,
            }) => save_check(room, section_id, &answers, &state.pool).await,
            Err(reason) => Some(reason),
        },
    };
    match refusal {
        Some(reason) => send(socket, &ServerMessage::Refused { reason }).await,
        None => true,
    }
}

/// Records the answers of a check (domain rule 3); on failure the section
/// opens again and the reason is returned.
async fn save_check(
    room: &Room,
    section_id: i64,
    answers: &[LessonAnswer],
    pool: &PgPool,
) -> Option<String> {
    match insert_answers(pool, answers).await {
        Ok(()) => {
            room.check_saved();
            None
        }
        Err(error) => {
            tracing::error!(%error, lesson = room.id, section = section_id, "lesson: answers not saved");
            room.undo_check(section_id);
            Some("The answers could not be saved; check again.".to_owned())
        }
    }
}

/// Inserts the answers of one check in one transaction.
async fn insert_answers(pool: &PgPool, answers: &[LessonAnswer]) -> Result<(), db::Error> {
    let mut transaction = pool.begin().await?;
    for answer in answers {
        sqlx::query!(
            "INSERT INTO answer_events
                 (student_id, exam_item_id, mode, answer, correct, response_ms, total_ms)
             VALUES ($1, $2, 'lesson', $3, $4, $5, $6)",
            answer.student_id,
            answer.item_id,
            answer.answer,
            answer.correct,
            answer.response_ms,
            answer.total_ms
        )
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}
