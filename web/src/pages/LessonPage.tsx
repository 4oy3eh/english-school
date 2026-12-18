import { Link, useParams } from "@tanstack/react-router";
import {
  type ClientMessage,
  type Exam,
  type RoomView,
  useLessonExam,
} from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import { SyncedAudio } from "../lesson/SyncedAudio.tsx";
import { useLessonRoom } from "../lesson/useLessonRoom.ts";
import { ServerProblem } from "./ServerProblem.tsx";

/**
 * A live lesson on an exam, for the teacher and the students: everyone
 * sees the same section and hears the recording at the same place. No
 * timer in a lesson.
 */
export function LessonPage() {
  const { lessonId } = useParams({ from: "/lessons/$lessonId" });
  const exam = useLessonExam(Number(lessonId));

  if (exam.isPending) {
    return <p>Loading…</p>;
  }
  if (exam.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = exam.data.status;
  if (exam.data.status !== 200) {
    return status === 404 ? (
      <p role="alert">
        This lesson is over or does not exist. <Link to="/">Home</Link>
      </p>
    ) : (
      <ServerProblem status={status} forRole="member of this lesson" />
    );
  }
  return <Room lessonId={Number(lessonId)} exam={exam.data.data} />;
}

/** The connected room: controls, the current section and the people. */
function Room({ lessonId, exam }: { lessonId: number; exam: Exam }) {
  const live = useLessonRoom(lessonId);
  const { room, send } = live;
  if (live.status === "ended") {
    return (
      <p>
        The lesson has ended. <Link to="/">Home</Link>
      </p>
    );
  }
  if (!room) {
    return <p>Joining the lesson…</p>;
  }
  const isTeacher = room.people.some(
    (person) => person.user_id === room.you && person.role === "teacher",
  );
  const canControl = isTeacher || room.control === "everyone";
  const section = exam.sections[room.section_index];
  const checked = section !== undefined && room.checked_sections.includes(section.id);
  return (
    <section>
      <h2>{exam.title}</h2>
      <p>
        {room.answer_mode === "shared" ? "Answering together." : "Everyone answers for themselves."}{" "}
        {room.control === "teacher" ? "The teacher has control." : "Everyone has control."}
        {live.status === "reconnecting" ? <strong> Reconnecting…</strong> : null}
      </p>
      {isTeacher ? <TeacherControls room={room} send={send} /> : null}
      {live.refusal ? (
        <p role="alert">
          {live.refusal}{" "}
          <button type="button" onClick={live.clearRefusal}>
            OK
          </button>
        </p>
      ) : null}
      <div className="exam-layout">
        <SectionList exam={exam} room={room} canControl={canControl} send={send} />
        {section ? (
          <div>
            <ExamSection
              key={section.id}
              examId={exam.id}
              section={section}
              showAnswers={checked}
              answering={answering(room, isTeacher, canControl, checked, send)}
              itemExtra={
                isTeacher ? (itemId) => <TheirAnswers room={room} itemId={itemId} /> : undefined
              }
              renderAudio={(src) => (
                <SyncedAudio
                  src={src}
                  audio={room.audio}
                  receivedAt={live.receivedAt}
                  canControl={canControl}
                  send={send}
                />
              )}
            />
            {canControl && !checked ? (
              <button type="button" onClick={() => send({ type: "check" })}>
                Check this section
              </button>
            ) : null}
          </div>
        ) : null}
        <People room={room} />
      </div>
    </section>
  );
}

/**
 * The answers this user sees and may give: their own in an individual
 * lesson, the room's one in a shared lesson.
 */
function answering(
  room: RoomView,
  isTeacher: boolean,
  canControl: boolean,
  checked: boolean,
  send: (message: ClientMessage) => void,
): Answering {
  const shared = room.answer_mode === "shared";
  const mayAnswer = shared ? canControl : !isTeacher;
  return {
    valueOf: (itemId) =>
      room.answers.find(
        (answer) => answer.item_id === itemId && (shared || answer.user_id === room.you),
      )?.answer ?? "",
    onAnswer: (itemId, answer) => send({ type: "answer", item_id: itemId, answer }),
    disabled: checked || !mayAnswer,
  };
}

/** The teacher's buttons: who has control, and ending the lesson. */
function TeacherControls({
  room,
  send,
}: {
  room: RoomView;
  send: (message: ClientMessage) => void;
}) {
  const next = room.control === "teacher" ? "everyone" : "teacher";
  return (
    <p>
      <button type="button" onClick={() => send({ type: "set_control", control: next })}>
        {next === "everyone" ? "Give control to everyone" : "Take control back"}
      </button>{" "}
      <button type="button" onClick={() => send({ type: "end" })}>
        End the lesson
      </button>
    </p>
  );
}

/** The sections; whoever has control jumps to one for everyone. */
function SectionList({
  exam,
  room,
  canControl,
  send,
}: {
  exam: Exam;
  room: RoomView;
  canControl: boolean;
  send: (message: ClientMessage) => void;
}) {
  return (
    <nav aria-label="Sections">
      <ol>
        {exam.sections.map((each, position) => (
          <li key={each.id}>
            <button
              type="button"
              disabled={!canControl}
              aria-current={position === room.section_index ? "true" : undefined}
              onClick={() => send({ type: "go_to", section_index: position })}
            >
              {each.title}
              {room.checked_sections.includes(each.id) ? " ✓" : ""}
            </button>
          </li>
        ))}
      </ol>
    </nav>
  );
}

/** For the teacher: every answer given to an item, marked once checked. */
function TheirAnswers({ room, itemId }: { room: RoomView; itemId: number }) {
  const given = room.answers.filter((answer) => answer.item_id === itemId);
  if (given.length === 0) {
    return null;
  }
  return (
    <ul className="lesson-answers">
      {given.map((answer) => (
        <li key={answer.user_id}>
          {answer.username}: {answer.answer}
          {answer.correct === true ? " ✓" : answer.correct === false ? " ✗" : ""}
        </li>
      ))}
    </ul>
  );
}

/** Who is in the room and who is connected. */
function People({ room }: { room: RoomView }) {
  return (
    <aside aria-label="People">
      <ul>
        {room.people.map((person) => (
          <li key={person.user_id}>
            {person.online ? "●" : "○"} {person.username}
            {person.role === "teacher" ? " (teacher)" : ""}
          </li>
        ))}
      </ul>
    </aside>
  );
}
