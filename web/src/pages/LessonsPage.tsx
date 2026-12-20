import { Trans } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { type LessonSummary, useListLessons } from "../api/generated/api.ts";
import { Loading, ServerProblem, Unreachable } from "./ServerProblem.tsx";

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
        <p>
          <Trans>No lesson is open for you now.</Trans>
        </p>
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
