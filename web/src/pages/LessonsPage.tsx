import { Trans } from "@lingui/react/macro";
import { Link, useRouteContext } from "@tanstack/react-router";
import { CalendarX } from "lucide-react";
import { EmptyState } from "@/components/states/EmptyState";
import { type LessonSummary, useListLessons } from "../api/generated/api.ts";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";

/** One open lesson: its exam (a link to the room), the teacher and the mode. */
function LessonRow({ lesson }: { lesson: LessonSummary }) {
  const { teacher } = lesson;
  return (
    <li className="flex flex-col gap-1 p-4">
      <Link
        to="/lessons/$lessonId"
        params={{ lessonId: String(lesson.id) }}
        className="font-medium text-primary underline-offset-4 hover:underline"
      >
        {lesson.exam_title}
      </Link>
      <p className="text-muted-foreground">
        {lesson.answer_mode === "individual" ? (
          <Trans>With {teacher}. Everyone answers for themselves.</Trans>
        ) : (
          <Trans>With {teacher}.</Trans>
        )}
      </p>
    </li>
  );
}

/**
 * What to do without an open lesson: a teacher starts one from an exam's
 * preview; a student waits for the teacher's invitation.
 */
function NoLessonNext() {
  const { me } = useRouteContext({ from: "/app" });
  return me.role === "teacher" ? (
    <Trans>
      Start one from an exam: open it in <Link to="/teacher/exams">Exams</Link>.
    </Trans>
  ) : (
    <Trans>When your teacher starts a lesson, it appears here.</Trans>
  );
}

/** The open lessons the user may join: a teacher's own, a student's invitations. */
export function LessonsPage() {
  const lessons = useListLessons({ query: { refetchInterval: 5000 } });

  if (lessons.isPending) {
    return <Loading />;
  }
  if (lessons.isError) {
    return <Unreachable />;
  }
  const status: number = lessons.data.status;
  if (lessons.data.status !== 200) {
    return <ServerProblem status={status} forRole="user" />;
  }
  return (
    <div className="flex max-w-2xl flex-col gap-4">
      <h1 className="text-2xl font-semibold">
        <Trans>Lessons</Trans>
      </h1>
      {lessons.data.data.length === 0 ? (
        <EmptyState
          icon={CalendarX}
          title={<Trans>No lesson is open for you now.</Trans>}
          next={<NoLessonNext />}
        />
      ) : (
        <ul className="flex flex-col divide-y rounded-lg border">
          {lessons.data.data.map((lesson) => (
            <LessonRow key={lesson.id} lesson={lesson} />
          ))}
        </ul>
      )}
    </div>
  );
}
