//! Lesson rooms in memory: who is in a room, what everyone sees, which
//! messages each member may send, and the answers recorded at a check. A
//! mock exam's room (step 5.1) runs an on-site test: the answers are in
//! the students' attempts, and the room keeps the pace and the part the
//! teacher shows.
//!
//! A room's state sits behind a `std` mutex that is never held across an
//! `.await`; a change is announced on a `broadcast` channel and every
//! connection then sends its own view, so a slow client only skips views.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicI64, Ordering},
    },
    time::{Duration, Instant},
};

use tokio::sync::broadcast;

use super::messages::{
    AnswerMode, AnswerView, AudioView, ClientMessage, Control, Pace, Person, RoomView,
};
use crate::{
    attempts::{
        TrackView,
        listening::{self, PlayerEvent, Progress, Refusal, Track},
        track_views,
    },
    auth::Role,
    exams::{Exam, Section, content::Level, item::Item},
    grading,
};

/// Views a slow connection may fall behind before it skips to the newest.
const CHANGES_CAPACITY: usize = 64;

/// Locks `mutex`, carrying on after a panic in another holder: a room's
/// state is always left consistent between statements.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A user of a room: id and username.
#[derive(Debug, Clone)]
pub struct Member {
    /// User id.
    pub id: i64,
    /// Username.
    pub username: String,
}

/// What a connection learns from the channel of its room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The state changed: send a new view.
    Updated,
    /// The teacher ended the lesson.
    Ended,
}

/// Every open room, by id.
#[derive(Debug, Default)]
pub struct Rooms {
    next_id: AtomicI64,
    rooms: Mutex<HashMap<i64, Arc<Room>>>,
}

/// What a room opens with.
#[derive(Debug)]
pub struct RoomSetup {
    /// The teacher who opens it.
    pub teacher: Member,
    /// The students who may join.
    pub students: Vec<Member>,
    /// The exam, answer key included; for a mock exam, with the sections
    /// of its papers only.
    pub exam: Exam,
    /// Who has control at the start.
    pub control: Control,
    /// How the room answers.
    pub answer_mode: AnswerMode,
    /// The on-site test of a mock exam.
    pub assignment_id: Option<i64>,
    /// Who moves through the parts of a mock exam at the start.
    pub pace: Pace,
    /// Whether the teacher already stopped the mock exam's test.
    pub stopped: bool,
}

impl Rooms {
    /// Opens a room as `setup` says and returns it; a test has one room at
    /// most, so the one open on the same test is returned instead.
    pub fn open(&self, setup: RoomSetup) -> Arc<Room> {
        let mut rooms = lock(&self.rooms);
        let same_test = setup.assignment_id.and_then(|test| {
            rooms
                .values()
                .find(|room| room.assignment_id == Some(test))
                .cloned()
        });
        if let Some(room) = same_test {
            return room;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let room = Arc::new(Room::new(id, setup));
        rooms.insert(id, Arc::clone(&room));
        room
    }

    /// The open room of on-site test `assignment_id`.
    pub fn of_test(&self, assignment_id: i64) -> Option<Arc<Room>> {
        lock(&self.rooms)
            .values()
            .find(|room| room.assignment_id == Some(assignment_id))
            .cloned()
    }

    /// Tells the room of test `assignment_id`, if one is open, that an
    /// attempt or the test changed: its teacher reads the progress again.
    pub fn test_changed(&self, assignment_id: i64) {
        if let Some(room) = self.of_test(assignment_id) {
            room.announce(Change::Updated);
        }
    }

    /// Tells the room of test `assignment_id`, if one is open, that the
    /// teacher stopped the test: every snapshot says so from now on, so a
    /// student's screen ends the test at once.
    pub fn test_stopped(&self, assignment_id: i64) {
        if let Some(room) = self.of_test(assignment_id) {
            lock(&room.state).stopped = true;
            room.announce(Change::Updated);
        }
    }

    /// The only part where students of test `assignment_id` may answer:
    /// the part the teacher shows, while a room runs it teacher-paced.
    pub fn paced_section(&self, assignment_id: i64) -> Option<i64> {
        let room = self.of_test(assignment_id)?;
        let state = lock(&room.state);
        if state.pace != Pace::Teacher {
            return None;
        }
        room.exam
            .sections
            .get(state.section_index)
            .map(|section| section.id)
    }

    /// The open room `id`.
    pub fn get(&self, id: i64) -> Option<Arc<Room>> {
        lock(&self.rooms).get(&id).cloned()
    }

    /// Closes room `id` and tells its connections.
    pub fn close(&self, id: i64) {
        if let Some(room) = lock(&self.rooms).remove(&id) {
            room.announce(Change::Ended);
        }
    }

    /// Every open room, newest first.
    pub fn all(&self) -> Vec<Arc<Room>> {
        let mut rooms: Vec<_> = lock(&self.rooms).values().cloned().collect();
        rooms.sort_by_key(|room| std::cmp::Reverse(room.id));
        rooms
    }

    /// The rooms `user_id` may join, newest first.
    pub fn joinable_by(&self, user_id: i64) -> Vec<Arc<Room>> {
        let mut rooms: Vec<_> = lock(&self.rooms)
            .values()
            .filter(|room| room.may_join(user_id))
            .cloned()
            .collect();
        rooms.sort_by_key(|room| std::cmp::Reverse(room.id));
        rooms
    }

    /// Whether a room on exam `exam_id` is open: the exam may then be
    /// neither unpublished nor deleted.
    pub fn exam_in_use(&self, exam_id: i64) -> bool {
        lock(&self.rooms)
            .values()
            .any(|room| room.exam.id == exam_id)
    }

    /// Whether student `user_id` is in an open room on exam `exam_id` (and
    /// may load its pictures and recordings).
    pub fn student_sees_exam(&self, user_id: i64, exam_id: i64) -> bool {
        lock(&self.rooms)
            .values()
            .any(|room| room.exam.id == exam_id && room.is_student(user_id))
    }
}

/// An answer as given.
#[derive(Debug, Clone)]
struct Given {
    by: i64,
    answer: String,
    at: Instant,
}

/// The recording of the current section.
#[derive(Debug, Clone)]
struct Audio {
    /// Asset id of the recording; sections with the same one share it.
    track: Option<String>,
    playing: bool,
    /// Position at `since`.
    position_ms: u64,
    since: Instant,
}

impl Audio {
    /// The recording `track`, stopped at its start.
    fn stopped(track: Option<String>) -> Self {
        Self {
            track,
            playing: false,
            position_ms: 0,
            since: Instant::now(),
        }
    }

    /// Position now.
    fn position_ms(&self) -> u64 {
        if self.playing {
            let elapsed = u64::try_from(self.since.elapsed().as_millis()).unwrap_or(u64::MAX);
            self.position_ms.saturating_add(elapsed)
        } else {
            self.position_ms
        }
    }

    /// Plays or stops from `position_ms`.
    fn set(&mut self, playing: bool, position_ms: u64) {
        self.playing = playing;
        self.position_ms = position_ms;
        self.since = Instant::now();
    }
}

/// What can change in a room.
#[derive(Debug)]
struct State {
    control: Control,
    section_index: usize,
    /// When each section was first shown; response times count from it.
    first_shown: HashMap<i64, Instant>,
    audio: Audio,
    /// Who moves through the parts of a mock exam.
    pace: Pace,
    /// Whether the teacher stopped the mock exam's test.
    stopped: bool,
    /// Where each of the room's tracks stands, in their order.
    track_progress: Vec<Progress>,
    /// The shared answer of each item, by item.
    answers: HashMap<i64, Given>,
    checked: HashSet<i64>,
    /// Open connections per user.
    online: HashMap<i64, usize>,
}

/// An answer to record when a section is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonAnswer {
    /// The student who gave it.
    pub student_id: i64,
    /// The exam item.
    pub item_id: i64,
    /// What they answered.
    pub answer: String,
    /// Whether it is right.
    pub correct: bool,
    /// From the section first being shown to the last change of the answer.
    pub response_ms: i32,
    /// From the section first being shown to the check.
    pub total_ms: i32,
}

/// What a message did.
#[derive(Debug)]
pub enum Applied {
    /// The state changed.
    Changed,
    /// Section `section_id` is checked: record `answers`, then call
    /// [`Room::check_saved`] or, if that fails, [`Room::undo_check`].
    Check {
        /// The checked section.
        section_id: i64,
        /// The students' answers in it.
        answers: Vec<LessonAnswer>,
    },
    /// The teacher ended the lesson.
    End,
}

/// One open lesson: its members, its exam and its state.
#[derive(Debug)]
pub struct Room {
    /// Room id.
    pub id: i64,
    /// The teacher who opened it.
    pub teacher: Member,
    /// The students who may join.
    pub students: Vec<Member>,
    /// The exam, answer key included.
    pub exam: Exam,
    /// How the room answers; fixed when it opens.
    pub answer_mode: AnswerMode,
    /// The on-site test of a mock exam.
    pub assignment_id: Option<i64>,
    /// The recordings of a mock exam's Listening paper, in play order,
    /// played from the teacher's screen; none otherwise.
    tracks: Vec<Track>,
    state: Mutex<State>,
    changes: broadcast::Sender<Change>,
}

impl Room {
    /// A room showing the first section.
    fn new(id: i64, setup: RoomSetup) -> Self {
        let RoomSetup {
            teacher,
            students,
            exam,
            control,
            answer_mode,
            assignment_id,
            pace,
            stopped,
        } = setup;
        let mut first_shown = HashMap::new();
        if let Some(section) = exam.sections.first() {
            first_shown.insert(section.id, Instant::now());
        }
        let track = exam.sections.first().and_then(track_of);
        let tracks = if answer_mode == AnswerMode::Individual {
            listening::tracks((exam.sections.iter()).map(|s| (s.id, s.paper, &s.stimulus)))
        } else {
            Vec::new()
        };
        let state = State {
            control,
            section_index: 0,
            first_shown,
            audio: Audio::stopped(track),
            pace,
            stopped,
            track_progress: vec![Progress::default(); tracks.len()],
            answers: HashMap::new(),
            checked: HashSet::new(),
            online: HashMap::new(),
        };
        Self {
            id,
            teacher,
            students,
            exam,
            answer_mode,
            assignment_id,
            tracks,
            state: Mutex::new(state),
            changes: broadcast::channel(CHANGES_CAPACITY).0,
        }
    }

    /// Whether `user_id` is the teacher or one of the students.
    #[must_use]
    pub fn may_join(&self, user_id: i64) -> bool {
        user_id == self.teacher.id || self.is_student(user_id)
    }

    fn is_student(&self, user_id: i64) -> bool {
        self.students.iter().any(|student| student.id == user_id)
    }

    /// The channel that announces changes.
    pub fn subscribe(&self) -> broadcast::Receiver<Change> {
        self.changes.subscribe()
    }

    /// Tells every connection; nobody listening is fine.
    fn announce(&self, change: Change) {
        // `send` fails only when no connection is subscribed.
        self.changes.send(change).ok();
    }

    /// Counts a connection of `user_id` opening or closing.
    pub fn set_online(&self, user_id: i64, connected: bool) {
        {
            let mut state = lock(&self.state);
            let count = state.online.entry(user_id).or_default();
            *count = if connected {
                *count + 1
            } else {
                count.saturating_sub(1)
            };
        }
        self.announce(Change::Updated);
    }

    /// Applies a message of `user_id` and announces the change.
    ///
    /// # Errors
    ///
    /// Why the message was refused, in words for the user.
    pub fn apply(&self, user_id: i64, message: ClientMessage) -> Result<Applied, String> {
        let applied = {
            let mut state = lock(&self.state);
            self.apply_locked(&mut state, user_id, message)?
        };
        if matches!(applied, Applied::Changed) {
            self.announce(Change::Updated);
        }
        Ok(applied)
    }

    fn apply_locked(
        &self,
        state: &mut State,
        user_id: i64,
        message: ClientMessage,
    ) -> Result<Applied, String> {
        let is_teacher = user_id == self.teacher.id;
        let has_control = is_teacher || state.control == Control::Everyone;
        let mock_exam = self.answer_mode == AnswerMode::Individual;
        if let Some(reason) = refusal_of(&message, is_teacher, mock_exam) {
            return Err(reason.into());
        }
        match message {
            ClientMessage::SetControl { control } => state.control = control,
            ClientMessage::SetPace { pace } => state.pace = pace,
            ClientMessage::End => return Ok(Applied::End),
            ClientMessage::Track { section_id, event } => self.track(state, section_id, event)?,
            ClientMessage::Answer { item_id, answer } => {
                self.answer(state, user_id, item_id, &answer)?;
            }
            _ if !has_control => return Err("The teacher has control in this lesson.".into()),
            ClientMessage::Play { position_ms } => state.audio.set(true, position_ms),
            ClientMessage::Pause { position_ms } => state.audio.set(false, position_ms),
            ClientMessage::Seek { position_ms } => {
                let playing = state.audio.playing;
                state.audio.set(playing, position_ms);
            }
            ClientMessage::GoTo { section_index } => self.go_to(state, section_index)?,
            ClientMessage::Check => return self.check(state),
        }
        Ok(Applied::Changed)
    }

    /// Shows section `index` to everyone; a different recording starts
    /// stopped at its beginning.
    fn go_to(&self, state: &mut State, index: u32) -> Result<(), String> {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        let section = self
            .exam
            .sections
            .get(index)
            .ok_or("There is no such section.")?;
        state.section_index = index;
        state
            .first_shown
            .entry(section.id)
            .or_insert_with(Instant::now);
        let track = track_of(section);
        if track != state.audio.track {
            state.audio = Audio::stopped(track);
        }
        Ok(())
    }

    /// Applies the teacher's player `event` to the track starting at
    /// `section_id`, by the exam's rules (step 3.2c).
    fn track(&self, state: &mut State, section_id: i64, event: PlayerEvent) -> Result<(), String> {
        if !event.position_ok() {
            return Err("The position is outside the recording.".into());
        }
        let index = (self.tracks.iter())
            .position(|track| track.section_id == section_id)
            .ok_or("No recording starts at this part.")?;
        let next = listening::apply(&self.tracks, &state.track_progress, index, event).map_err(
            |refusal| {
                tracing::info!(
                    lesson = self.id,
                    section_id,
                    ?event,
                    ?refusal,
                    "lesson: track refused"
                );
                refusal_text(refusal)
            },
        )?;
        if let Some(slot) = state.track_progress.get_mut(index) {
            if *slot != next {
                tracing::info!(
                    lesson = self.id,
                    section_id,
                    ?event,
                    ?next,
                    "lesson: track moved"
                );
            }
            *slot = next;
        }
        Ok(())
    }

    /// Sets or clears an answer to an item of the current section.
    fn answer(
        &self,
        state: &mut State,
        user_id: i64,
        item_id: i64,
        answer: &str,
    ) -> Result<(), String> {
        let section = self.current(state)?;
        let item = section
            .items
            .iter()
            .find(|each| each.id == item_id)
            .ok_or("This question is not in the current section.")?;
        if grading::grade(&item.item, "", self.exam.level).is_none() {
            return Err("This question is marked by a person, not in a lesson.".into());
        }
        if state.checked.contains(&section.id) {
            return Err("This section is checked already.".into());
        }
        if user_id != self.teacher.id && state.control != Control::Everyone {
            return Err("The teacher has control in this lesson.".into());
        }
        let answer = answer.trim().to_owned();
        if answer.is_empty() {
            state.answers.remove(&item_id);
        } else {
            let given = Given {
                by: user_id,
                answer,
                at: Instant::now(),
            };
            state.answers.insert(item_id, given);
        }
        Ok(())
    }

    /// Marks the current section checked and collects its students'
    /// answers for the record.
    fn check(&self, state: &mut State) -> Result<Applied, String> {
        let section = self.current(state)?;
        if !state.checked.insert(section.id) {
            return Err("This section is checked already.".into());
        }
        if self.assignment_id.is_some() {
            // A mock exam's answers are the attempts': its check reveals
            // them and records nothing more (step 5.1g).
            return Ok(Applied::Changed);
        }
        let shown = state
            .first_shown
            .get(&section.id)
            .copied()
            .unwrap_or_else(Instant::now);
        let total_ms = millis(shown.elapsed());
        let mut answers = Vec::new();
        for exam_item in &section.items {
            let Some(given) = state.answers.get(&exam_item.id) else {
                continue;
            };
            if self.is_student(given.by) {
                answers.push(LessonAnswer {
                    student_id: given.by,
                    item_id: exam_item.id,
                    answer: given.answer.clone(),
                    correct: is_right(&exam_item.item, &given.answer, self.exam.level),
                    response_ms: millis(given.at.saturating_duration_since(shown)),
                    total_ms,
                });
            }
        }
        Ok(Applied::Check {
            section_id: section.id,
            answers,
        })
    }

    /// The answers of a check are recorded: everyone sees the result.
    pub fn check_saved(&self) {
        self.announce(Change::Updated);
    }

    /// Recording the answers of a check failed: the section opens again.
    pub fn undo_check(&self, section_id: i64) {
        lock(&self.state).checked.remove(&section_id);
    }

    /// The section everyone sees.
    fn current(&self, state: &State) -> Result<&Section, String> {
        self.exam
            .sections
            .get(state.section_index)
            .ok_or_else(|| "The exam has no sections.".to_owned())
    }

    /// Whether a part's answers were revealed (checked).
    #[must_use]
    pub fn has_checked(&self) -> bool {
        !lock(&self.state).checked.is_empty()
    }

    /// The items of the parts revealed so far.
    #[must_use]
    pub fn checked_items(&self) -> Vec<i64> {
        let state = lock(&self.state);
        (self.exam.sections.iter())
            .filter(|section| state.checked.contains(&section.id))
            .flat_map(|section| section.items.iter().map(|item| item.id))
            .collect()
    }

    /// The attempts' answers to revealed items, each marked right or not
    /// by the exam's rules: `(student, item, answer)` in.
    #[must_use]
    pub fn reviewed(&self, answers: Vec<(i64, i64, String)>) -> Vec<AnswerView> {
        let items: HashMap<i64, &Item> = (self.exam.sections.iter())
            .flat_map(|section| section.items.iter().map(|item| (item.id, &item.item)))
            .collect();
        answers
            .into_iter()
            .filter_map(|(student, item_id, answer)| {
                let item = items.get(&item_id)?;
                Some(AnswerView {
                    item_id,
                    user_id: student,
                    username: self.username(student),
                    correct: Some(is_right(item, &answer, self.exam.level)),
                    answer,
                })
            })
            .collect()
    }

    /// The exam as `user_id` gets it. A student of a mock exam gets the
    /// questions and keys of the revealed parts only: the other parts come
    /// without items, so no key reaches the student during the test.
    #[must_use]
    pub fn exam_for(&self, user_id: i64) -> Exam {
        let mut exam = self.exam.clone();
        if self.assignment_id.is_some() && user_id != self.teacher.id {
            let state = lock(&self.state);
            for section in &mut exam.sections {
                if !state.checked.contains(&section.id) {
                    section.items.clear();
                }
            }
        }
        exam
    }

    /// The room as `user_id` sees it.
    #[must_use]
    pub fn view(&self, user_id: i64) -> RoomView {
        let state = lock(&self.state);
        let mut answers: Vec<AnswerView> = state
            .answers
            .iter()
            .map(|(item_id, given)| self.answer_view(&state, *item_id, given))
            .collect();
        answers.sort_by_key(|answer| (answer.item_id, answer.user_id));
        let mut checked_sections: Vec<i64> = state.checked.iter().copied().collect();
        checked_sections.sort_unstable();
        RoomView {
            lesson_id: self.id,
            exam_id: self.exam.id,
            you: user_id,
            control: state.control,
            answer_mode: self.answer_mode,
            assignment_id: self.assignment_id,
            pace: state.pace,
            stopped: state.stopped,
            section_index: u32::try_from(state.section_index).unwrap_or(u32::MAX),
            audio: AudioView {
                playing: state.audio.playing,
                position_ms: state.audio.position_ms(),
            },
            checked_sections,
            answers,
            people: self.people(&state),
            progress: Vec::new(),
            tracks: self.track_views(&state),
        }
    }

    fn track_views(&self, state: &State) -> Vec<TrackView> {
        track_views(self.tracks.clone(), &state.track_progress)
    }

    fn answer_view(&self, state: &State, item_id: i64, given: &Given) -> AnswerView {
        let checked = self.exam.sections.iter().find(|section| {
            state.checked.contains(&section.id)
                && section.items.iter().any(|item| item.id == item_id)
        });
        let correct = checked
            .and_then(|section| section.items.iter().find(|item| item.id == item_id))
            .map(|exam_item| is_right(&exam_item.item, &given.answer, self.exam.level));
        AnswerView {
            item_id,
            user_id: given.by,
            username: self.username(given.by),
            answer: given.answer.clone(),
            correct,
        }
    }

    fn username(&self, user_id: i64) -> String {
        std::iter::once(&self.teacher)
            .chain(&self.students)
            .find(|member| member.id == user_id)
            .map_or_else(String::new, |member| member.username.clone())
    }

    fn people(&self, state: &State) -> Vec<Person> {
        let online = |id: i64| state.online.get(&id).is_some_and(|count| *count > 0);
        std::iter::once((&self.teacher, Role::Teacher))
            .chain(self.students.iter().map(|student| (student, Role::Student)))
            .map(|(member, role)| Person {
                user_id: member.id,
                username: member.username.clone(),
                role,
                online: online(member.id),
            })
            .collect()
    }
}

/// Why `message` is refused for who sends it and what the room runs, if
/// it is; control is checked after.
fn refusal_of(message: &ClientMessage, is_teacher: bool, mock_exam: bool) -> Option<&'static str> {
    let teacher_only = matches!(
        message,
        ClientMessage::SetControl { .. }
            | ClientMessage::End
            | ClientMessage::SetPace { .. }
            | ClientMessage::Track { .. }
    ) || (mock_exam
        && matches!(message, ClientMessage::GoTo { .. } | ClientMessage::Check));
    if teacher_only && !is_teacher {
        return Some("Only the teacher can do this.");
    }
    match message {
        ClientMessage::SetPace { .. } | ClientMessage::Track { .. } if !mock_exam => {
            Some("This lesson is not a mock exam.")
        }
        ClientMessage::Play { .. } | ClientMessage::Pause { .. } | ClientMessage::Seek { .. }
            if mock_exam =>
        {
            Some("In a mock exam the recordings follow the exam's rules.")
        }
        ClientMessage::Answer { .. } if mock_exam => {
            Some("In a mock exam the students answer in the test.")
        }
        _ => None,
    }
}

/// A refused report of the teacher's player, in words for the teacher.
fn refusal_text(refusal: Refusal) -> String {
    match refusal {
        Refusal::NotItsTurn => {
            "This recording cannot play now: one before it has not ended, or one after it started."
        }
        Refusal::NoPlaysLeft => "This recording has no plays left.",
        Refusal::NotNow => "This does not fit where the recording stands.",
    }
    .to_owned()
}

/// Asset id of the recording a section plays, if any.
fn track_of(section: &Section) -> Option<String> {
    (section.stimulus.playback()).map(|playback| playback.asset_id.to_owned())
}

/// Whether `answer` to `item` earns every mark, by the exam's grading
/// rules. Items a person marks take no answers in a lesson (`answer`
/// refuses them), so they are never right.
fn is_right(item: &Item, answer: &str, level: Level) -> bool {
    grading::grade(item, answer, level).is_some_and(|mark| mark.is_full())
}

/// Milliseconds as stored (`integer`), saturating.
fn millis(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}
