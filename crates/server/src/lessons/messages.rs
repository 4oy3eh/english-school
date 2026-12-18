//! What travels over the lesson room's WebSocket, and the HTTP bodies of the
//! lesson routes. Both enums are OpenAPI components, so the web app gets
//! their TypeScript types from the same generator as the HTTP API.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::Role;

/// Who may switch sections, play, pause, seek and check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    /// Only the teacher.
    Teacher,
    /// The teacher and every student in the room.
    Everyone,
}

/// How the room answers the questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnswerMode {
    /// One answer per question for the whole room, set by whoever has
    /// control.
    Shared,
    /// Every student answers for themselves (a mock exam), then the room
    /// checks together.
    Individual,
}

/// A message from a client to the room.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Start the recording from `position_ms` for everyone.
    Play {
        /// Position in the recording, in milliseconds.
        position_ms: u64,
    },
    /// Stop the recording at `position_ms` for everyone.
    Pause {
        /// Position in the recording, in milliseconds.
        position_ms: u64,
    },
    /// Move the recording to `position_ms` for everyone.
    Seek {
        /// Position in the recording, in milliseconds.
        position_ms: u64,
    },
    /// Show another section to everyone.
    GoTo {
        /// Index of the section in the exam, from 0.
        section_index: u32,
    },
    /// Set the answer to an item of the current section; an empty answer
    /// clears it.
    Answer {
        /// The exam item.
        item_id: i64,
        /// The option key (single choice, matching) or the typed text
        /// (gap fill).
        answer: String,
    },
    /// Reveal the answers of the current section and record them.
    Check,
    /// Teacher only: change who has control.
    SetControl {
        /// The new control mode.
        control: Control,
    },
    /// Teacher only: close the room for everyone.
    End,
}

/// A message from the room to a client.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// The whole room as this client may see it; sent on connecting and
    /// after every change, so a reconnecting client needs nothing else.
    Snapshot {
        /// The room's state.
        room: RoomView,
    },
    /// The client's last message was not applied.
    Refused {
        /// Why, in words for the user.
        reason: String,
    },
    /// The teacher ended the lesson; the server closes the connection.
    Ended,
}

/// The room's state as one user sees it.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RoomView {
    /// Lesson (room) id.
    pub lesson_id: i64,
    /// The exam the room runs.
    pub exam_id: i64,
    /// The user this view is for.
    pub you: i64,
    /// Who has control.
    pub control: Control,
    /// How the room answers.
    pub answer_mode: AnswerMode,
    /// Index of the section everyone sees.
    pub section_index: u32,
    /// The recording of the current section.
    pub audio: AudioView,
    /// Ids of the sections already checked: their answers are revealed and
    /// can no longer change.
    pub checked_sections: Vec<i64>,
    /// The answers this user may see: all for the teacher and in shared
    /// mode, their own for a student in individual mode.
    pub answers: Vec<AnswerView>,
    /// The teacher and the students of the room.
    pub people: Vec<Person>,
}

/// Where the recording is.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AudioView {
    /// Whether it is playing.
    pub playing: bool,
    /// Position when this view was made, in milliseconds.
    pub position_ms: u64,
}

/// One answer to one item.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AnswerView {
    /// The exam item.
    pub item_id: i64,
    /// Who set it.
    pub user_id: i64,
    /// Their username.
    pub username: String,
    /// The option key or the typed text.
    pub answer: String,
    /// Whether it is right; only once the item's section is checked.
    pub correct: Option<bool>,
}

/// A member of the room.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Person {
    /// User id.
    pub user_id: i64,
    /// Username.
    pub username: String,
    /// Teacher or student.
    pub role: Role,
    /// Whether they are connected now.
    pub online: bool,
}

/// A lesson room a teacher opens.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewLesson {
    /// A published exam.
    pub exam_id: i64,
    /// Students who may join; every id must be a student.
    pub student_ids: Vec<i64>,
    /// Who has control at the start.
    pub control: Control,
    /// How the room answers.
    pub answer_mode: AnswerMode,
}

/// Id of an opened lesson room.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OpenedLesson {
    /// The room's id.
    pub id: i64,
}

/// An open lesson room the user may join.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LessonSummary {
    /// Room id.
    pub id: i64,
    /// The exam it runs.
    pub exam_id: i64,
    /// The exam's title.
    pub exam_title: String,
    /// The teacher's username.
    pub teacher: String,
    /// How the room answers.
    pub answer_mode: AnswerMode,
}
