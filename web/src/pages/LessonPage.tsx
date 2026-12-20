import { Trans, useLingui } from "@lingui/react/macro";
import { Link, useParams } from "@tanstack/react-router";
import { Check, Circle, CircleDot, X } from "lucide-react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  type ClientMessage,
  type Exam,
  type RoomView,
  useLessonExam,
} from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import { SectionNav } from "../exam/SectionNav.tsx";
import { SyncedAudio } from "../lesson/SyncedAudio.tsx";
import { type LessonRoom, useLessonRoom } from "../lesson/useLessonRoom.ts";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";

/** The classes of a link back home inside a notice. */
const HOME_LINK = "text-primary underline underline-offset-4";

/**
 * A live lesson on an exam, for the teacher and the students: everyone
 * sees the same section and hears the recording at the same place. No
 * timer in a lesson.
 */
export function LessonPage() {
  const { lessonId } = useParams({ from: "/focus/lessons/$lessonId" });
  const exam = useLessonExam(Number(lessonId));

  if (exam.isPending) {
    return <Loading />;
  }
  if (exam.isError) {
    return <Unreachable />;
  }
  const status: number = exam.data.status;
  if (exam.data.status !== 200) {
    return status === 404 ? (
      <Problem>
        <Trans>This lesson is over or does not exist.</Trans>{" "}
        <Link to="/" className={HOME_LINK}>
          <Trans>Home</Trans>
        </Link>
      </Problem>
    ) : (
      <ServerProblem status={status} forRole="lesson" />
    );
  }
  return <Room lessonId={Number(lessonId)} exam={exam.data.data} />;
}

/** The lesson's title and how it runs: who answers, who has control. */
function RoomHeader({ exam, room, live }: { exam: Exam; room: RoomView; live: LessonRoom }) {
  return (
    <div className="flex flex-col gap-2">
      <h1 className="text-2xl font-semibold">{exam.title}</h1>
      <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-muted-foreground">
        {room.answer_mode === "shared" ? (
          <Trans>Answering together.</Trans>
        ) : (
          <Trans>Everyone answers for themselves.</Trans>
        )}{" "}
        {room.control === "teacher" ? (
          <Trans>The teacher has control.</Trans>
        ) : (
          <Trans>Everyone has control.</Trans>
        )}
        {live.status === "reconnecting" ? (
          <Badge variant="outline" className="text-foreground">
            <Trans>Reconnecting…</Trans>
          </Badge>
        ) : null}
      </p>
    </div>
  );
}

/** Why the room refused the last message (the server's words), until cleared. */
function Refusal({ reason, onClear }: { reason: string; onClear: () => void }) {
  return (
    <Problem>
      <span className="flex flex-wrap items-center gap-2">
        {reason}
        <Button type="button" variant="outline" size="sm" onClick={onClear}>
          <Trans>OK</Trans>
        </Button>
      </span>
    </Problem>
  );
}

/** The connected room: controls, the current section and the people. */
function Room({ lessonId, exam }: { lessonId: number; exam: Exam }) {
  const live = useLessonRoom(lessonId);
  const { room, send } = live;
  if (live.status === "ended") {
    return (
      <p>
        <Trans>The lesson has ended.</Trans>{" "}
        <Link to="/" className={HOME_LINK}>
          <Trans>Home</Trans>
        </Link>
      </p>
    );
  }
  if (!room) {
    return (
      <p className="text-muted-foreground">
        <Trans>Joining the lesson…</Trans>
      </p>
    );
  }
  const isTeacher = room.people.some(
    (person) => person.user_id === room.you && person.role === "teacher",
  );
  const canControl = isTeacher || room.control === "everyone";
  return (
    <div className="flex flex-col gap-6">
      <RoomHeader exam={exam} room={room} live={live} />
      {isTeacher ? <TeacherControls room={room} send={send} /> : null}
      {live.refusal ? <Refusal reason={live.refusal} onClear={live.clearRefusal} /> : null}
      <div className="flex flex-col gap-6 md:flex-row md:flex-wrap md:items-start lg:flex-nowrap">
        <div className="md:w-56 md:shrink-0">
          <RoomSections exam={exam} room={room} canControl={canControl} send={send} />
        </div>
        <CurrentSection
          exam={exam}
          room={room}
          live={live}
          isTeacher={isTeacher}
          canControl={canControl}
        />
        <div className="lg:w-48 lg:shrink-0">
          <People room={room} />
        </div>
      </div>
    </div>
  );
}

/** The section everyone is on, with its synced recording and the Check button. */
function CurrentSection({
  exam,
  room,
  live,
  isTeacher,
  canControl,
}: {
  exam: Exam;
  room: RoomView;
  live: LessonRoom;
  isTeacher: boolean;
  canControl: boolean;
}) {
  const { send } = live;
  const section = exam.sections[room.section_index];
  if (!section) {
    return null;
  }
  const checked = room.checked_sections.includes(section.id);
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-4">
      <ExamSection
        key={section.id}
        examId={exam.id}
        section={section}
        showAnswers={checked}
        answering={answering(room, isTeacher, canControl, checked, send)}
        itemExtra={isTeacher ? (itemId) => <TheirAnswers room={room} itemId={itemId} /> : undefined}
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
        <div>
          <Button type="button" onClick={() => send({ type: "check" })}>
            <Trans>Check this section</Trans>
          </Button>
        </div>
      ) : null}
    </div>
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
    // Writing is marked by a person, so a lesson takes no answer to it.
    openTasks: false,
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
  const teacherHasControl = room.control === "teacher";
  return (
    <div className="flex flex-wrap gap-2">
      <Button
        type="button"
        variant="outline"
        onClick={() =>
          send({ type: "set_control", control: teacherHasControl ? "everyone" : "teacher" })
        }
      >
        {teacherHasControl ? (
          <Trans>Give control to everyone</Trans>
        ) : (
          <Trans>Take control back</Trans>
        )}
      </Button>
      <EndLesson onEnd={() => send({ type: "end" })} />
    </div>
  );
}

/**
 * "End the lesson", asked again in a dialog first: ending closes the room
 * for everyone and cannot be undone.
 */
function EndLesson({ onEnd }: { onEnd: () => void }) {
  return (
    <AlertDialog>
      <AlertDialogTrigger className={buttonVariants({ variant: "destructive" })}>
        <Trans>End the lesson</Trans>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>End the lesson for everyone?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>The room closes for every student. It cannot be opened again.</Trans>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Keep the lesson</Trans>
          </AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onEnd}>
            <Trans>End the lesson</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** The sections; whoever has control jumps to one for everyone. */
function RoomSections({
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
  const { t } = useLingui();
  return (
    <SectionNav
      label={t`Sections`}
      titles={exam.sections.map((each) => ({
        id: each.id,
        title: each.title,
        checked: room.checked_sections.includes(each.id),
      }))}
      current={room.section_index}
      disabled={!canControl}
      onPick={(position) => send({ type: "go_to", section_index: position })}
    />
  );
}

/** For the teacher: every answer given to an item, marked once checked. */
function TheirAnswers({ room, itemId }: { room: RoomView; itemId: number }) {
  const given = room.answers.filter((answer) => answer.item_id === itemId);
  if (given.length === 0) {
    return null;
  }
  return (
    <ul className="flex flex-col gap-1 rounded-md bg-muted px-3 py-2 text-xs">
      {given.map((answer) => (
        <li key={answer.user_id} className="flex items-center gap-1">
          <span>
            {answer.username}: {answer.answer}
          </span>
          {answer.correct === true ? (
            <span className="inline-flex items-center gap-1">
              <Check aria-hidden className="size-4 text-success" />
              <Trans>correct</Trans>
            </span>
          ) : null}
          {answer.correct === false ? (
            <span className="inline-flex items-center gap-1">
              <X aria-hidden className="size-4 text-destructive" />
              <Trans>wrong</Trans>
            </span>
          ) : null}
        </li>
      ))}
    </ul>
  );
}

/** Who is in the room and who is connected. */
function People({ room }: { room: RoomView }) {
  const { t } = useLingui();
  return (
    <aside aria-label={t`People`}>
      <ul className="flex flex-col gap-1">
        {room.people.map((person) => (
          <li key={person.user_id} className="flex items-center gap-2">
            {person.online ? (
              <>
                <CircleDot aria-hidden className="size-4 shrink-0 text-success" />
                <span className="sr-only">
                  <Trans>online</Trans>
                </span>
              </>
            ) : (
              <>
                <Circle aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="sr-only">
                  <Trans>offline</Trans>
                </span>
              </>
            )}
            <span>
              {person.username}
              {person.role === "teacher" ? (
                <span className="text-muted-foreground">
                  {" "}
                  <Trans>(teacher)</Trans>
                </span>
              ) : null}
            </span>
          </li>
        ))}
      </ul>
    </aside>
  );
}
