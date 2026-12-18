//! Lesson rooms in memory: who is in a room, what everyone sees, which
//! messages each member may send, and the answers recorded at a check.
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
    AnswerMode, AnswerView, AudioView, ClientMessage, Control, Person, RoomView,
};
use crate::{
    auth::Role,
    exams::{Exam, Section, content::Item, content::Stimulus},
    flashcards::grade::is_correct,
};

/// Views a slow connection may fall behind before it skips to the newest.
const CHANGES_CAPACITY: usize = 64;

/// Answer slot of the shared answer of an item (individual answers use the
/// student's id, which is never 0).
const SHARED_SLOT: i64 = 0;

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

impl Rooms {
    /// Opens a room for `exam` and returns it.
    pub fn open(
        &self,
        teacher: Member,
        students: Vec<Member>,
        exam: Exam,
        control: Control,
        answer_mode: AnswerMode,
    ) -> Arc<Room> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let room = Arc::new(Room::new(id, teacher, students, exam, control, answer_mode));
        lock(&self.rooms).insert(id, Arc::clone(&room));
        room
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
    /// By item and slot ([`SHARED_SLOT`] or the student's id).
    answers: HashMap<(i64, i64), Given>,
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
    state: Mutex<State>,
    changes: broadcast::Sender<Change>,
}

impl Room {
    /// A room showing the first section.
    fn new(
        id: i64,
        teacher: Member,
        students: Vec<Member>,
        exam: Exam,
        control: Control,
        answer_mode: AnswerMode,
    ) -> Self {
        let mut first_shown = HashMap::new();
        if let Some(section) = exam.sections.first() {
            first_shown.insert(section.id, Instant::now());
        }
        let track = exam.sections.first().and_then(track_of);
        let state = State {
            control,
            section_index: 0,
            first_shown,
            audio: Audio::stopped(track),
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
        match message {
            ClientMessage::SetControl { control } if is_teacher => state.control = control,
            ClientMessage::End if is_teacher => return Ok(Applied::End),
            ClientMessage::SetControl { .. } | ClientMessage::End => {
                return Err("Only the teacher can do this.".into());
            }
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
        if matches!(item.item, Item::Unsupported { .. }) {
            return Err("This question type cannot be answered yet.".into());
        }
        if state.checked.contains(&section.id) {
            return Err("This section is checked already.".into());
        }
        let slot = match self.answer_mode {
            AnswerMode::Individual if self.is_student(user_id) => user_id,
            AnswerMode::Individual => {
                return Err("Students answer for themselves in this lesson.".into());
            }
            AnswerMode::Shared
                if user_id == self.teacher.id || state.control == Control::Everyone =>
            {
                SHARED_SLOT
            }
            AnswerMode::Shared => return Err("The teacher has control in this lesson.".into()),
        };
        let answer = answer.trim().to_owned();
        if answer.is_empty() {
            state.answers.remove(&(item_id, slot));
        } else {
            let given = Given {
                by: user_id,
                answer,
                at: Instant::now(),
            };
            state.answers.insert((item_id, slot), given);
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
        let shown = state
            .first_shown
            .get(&section.id)
            .copied()
            .unwrap_or_else(Instant::now);
        let total_ms = millis(shown.elapsed());
        let mut answers = Vec::new();
        for exam_item in &section.items {
            for ((item_id, _), given) in &state.answers {
                if *item_id == exam_item.id && self.is_student(given.by) {
                    answers.push(LessonAnswer {
                        student_id: given.by,
                        item_id: *item_id,
                        answer: given.answer.clone(),
                        correct: is_right(&exam_item.item, &given.answer),
                        response_ms: millis(given.at.saturating_duration_since(shown)),
                        total_ms,
                    });
                }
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

    /// The room as `user_id` sees it.
    #[must_use]
    pub fn view(&self, user_id: i64) -> RoomView {
        let state = lock(&self.state);
        let sees_all = user_id == self.teacher.id || self.answer_mode == AnswerMode::Shared;
        let mut answers: Vec<AnswerView> = state
            .answers
            .iter()
            .filter(|(_, given)| sees_all || given.by == user_id)
            .map(|((item_id, _), given)| self.answer_view(&state, *item_id, given))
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
            section_index: u32::try_from(state.section_index).unwrap_or(u32::MAX),
            audio: AudioView {
                playing: state.audio.playing,
                position_ms: state.audio.position_ms(),
            },
            checked_sections,
            answers,
            people: self.people(&state),
        }
    }

    fn answer_view(&self, state: &State, item_id: i64, given: &Given) -> AnswerView {
        let checked = self.exam.sections.iter().find(|section| {
            state.checked.contains(&section.id)
                && section.items.iter().any(|item| item.id == item_id)
        });
        let correct = checked
            .and_then(|section| section.items.iter().find(|item| item.id == item_id))
            .map(|exam_item| is_right(&exam_item.item, &given.answer));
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

/// Asset id of the recording a section plays, if any.
fn track_of(section: &Section) -> Option<String> {
    match &section.stimulus {
        Stimulus::AudioAsset { asset_id, .. } => Some(asset_id.clone()),
        _ => None,
    }
}

/// Whether `answer` is right for `item`: the option key, or for a gap one
/// of the accepted answers (case and extra spaces ignored).
fn is_right(item: &Item, answer: &str) -> bool {
    match item {
        Item::SingleChoice { correct, .. } | Item::Matching { correct, .. } => answer == correct,
        Item::GapFill {
            accepted,
            accepted_variants,
            ..
        } => accepted
            .iter()
            .chain(accepted_variants)
            .any(|expected| is_correct(answer, expected)),
        Item::Unsupported { .. } => false,
    }
}

/// Milliseconds as stored (`integer`), saturating.
fn millis(duration: Duration) -> i32 {
    i32::try_from(duration.as_millis()).unwrap_or(i32::MAX)
}
