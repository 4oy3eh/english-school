import { Link } from "@tanstack/react-router";
import { useListLessons } from "../api/generated/api.ts";
import { ServerProblem } from "./ServerProblem.tsx";

/** The open lessons the user may join: a teacher's own, a student's invitations. */
export function LessonsPage() {
  const lessons = useListLessons({ query: { refetchInterval: 5000 } });

  if (lessons.isPending) {
    return <p>Loading…</p>;
  }
  if (lessons.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = lessons.data.status;
  if (lessons.data.status !== 200) {
    return <ServerProblem status={status} forRole="user" />;
  }
  return (
    <section>
      <h2>Lessons</h2>
      {lessons.data.data.length === 0 ? (
        <p>No lesson is open for you now.</p>
      ) : (
        <ul>
          {lessons.data.data.map((lesson) => (
            <li key={lesson.id}>
              <Link to="/lessons/$lessonId" params={{ lessonId: String(lesson.id) }}>
                {lesson.exam_title}
              </Link>{" "}
              with {lesson.teacher}
              {lesson.answer_mode === "individual" ? " (everyone answers for themselves)" : ""}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
