//! What travels over the lesson room's WebSocket, and the HTTP bodies of the
//! lesson routes. Both enums are OpenAPI components, so the web app gets
//! their TypeScript types from the same generator as the HTTP API.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    attempts::{TrackView, listening::PlayerEvent, time::AttemptTime},
    auth::Role,
    exams::papers::Paper,
};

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
    /// Every student sits the exam alone as an on-site test with its
    /// server timer (a mock exam, step 5.1), then the room checks together.
    Individual,
}

/// Who moves through the parts of a mock exam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    /// Every student sees the part the teacher shows and answers only
    /// there.
    Teacher,
    /// Each student moves through the parts freely, as in a test.
    Student,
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
    /// Show another section to everyone; in a mock exam, the part the
    /// teacher shows (teacher only).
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
    /// Teacher only, in a mock exam: what the teacher's player did with
    /// the recording that starts at a part, by the exam's rules.
    Track {
        /// The part that starts the recording.
        section_id: i64,
        /// What the player did.
        event: PlayerEvent,
    },
    /// Teacher only, in a mock exam: change who moves through the parts.
    SetPace {
        /// The new pace.
        pace: Pace,
    },
    /// Teacher only: close the room for everyone.
    End,
}

/// A message from the room to a client.
#[derive(Debug, Clone, Serialize, ToSchema)]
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
#[derive(Debug, Clone, Serialize, ToSchema)]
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
    /// The on-site test the students sit in a mock exam; `null` when the
    /// room answers together.
    pub assignment_id: Option<i64>,
    /// Who moves through the parts of a mock exam.
    pub pace: Pace,
    /// Whether the teacher stopped the mock exam's test: every attempt was
    /// handed in, and nobody joins any more.
    pub stopped: bool,
    /// Index of the section everyone sees; in a mock exam, of the part the
    /// teacher shows. The sections of a mock exam are those of its papers.
    pub section_index: u32,
    /// The recording of the current section.
    pub audio: AudioView,
    /// Ids of the sections already checked: their answers are revealed and
    /// can no longer change.
    pub checked_sections: Vec<i64>,
    /// The room's shared answers; none in a mock exam, whose answers are
    /// in the students' attempts.
    pub answers: Vec<AnswerView>,
    /// The teacher and the students of the room.
    pub people: Vec<Person>,
    /// The teacher's view of a mock exam: a row per student. Empty for
    /// students and when the room answers together.
    pub progress: Vec<StudentProgress>,
    /// The recordings of a mock exam's Listening paper, played from the
    /// teacher's screen through one speaker; empty otherwise.
    pub tracks: Vec<TrackView>,
}

/// Where a student of a mock exam stands, for the teacher.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentProgress {
    /// The student.
    pub user_id: i64,
    /// The attempt's time; `null` until the student joined.
    pub time: Option<AttemptTime>,
    /// The part on the student's screen, once one was shown.
    pub section_id: Option<i64>,
    /// The questions answered, per part with at least one.
    pub answered: Vec<AnsweredPart>,
}

/// How many questions of a part a student answered.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AnsweredPart {
    /// The part.
    pub section_id: i64,
    /// Questions with an answer.
    pub count: u32,
}

/// Where the recording is.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AudioView {
    /// Whether it is playing.
    pub playing: bool,
    /// Position when this view was made, in milliseconds.
    pub position_ms: u64,
}

/// One answer to one item.
#[derive(Debug, Clone, Serialize, ToSchema)]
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
#[derive(Debug, Clone, Serialize, ToSchema)]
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
    /// A mock exam: the papers sat, at least one of the exam's. Ignored
    /// when the room answers together.
    #[serde(default)]
    pub papers: Vec<Paper>,
    /// A mock exam: the minutes, 1 to 600; `null` for the exam's minutes of
    /// the papers.
    #[serde(default)]
    pub minutes: Option<u16>,
    /// A mock exam: who moves through the parts at the start.
    #[serde(default = "student_pace")]
    pub pace: Pace,
}

/// The pace a mock exam starts with when none is given.
const fn student_pace() -> Pace {
    Pace::Student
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
    /// The on-site test of a mock exam.
    pub assignment_id: Option<i64>,
}
