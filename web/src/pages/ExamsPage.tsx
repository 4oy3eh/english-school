import { Link } from "@tanstack/react-router";
import { useListExams } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { ServerProblem } from "./ServerProblem.tsx";

/**
 * The school's exams for a teacher: drafts waiting for a preview and the
 * published ones. Exams are imported with `server import-exam`.
 */
export function ExamsPage() {
  const exams = useListExams();

  if (exams.isPending) {
    return <p>Loading…</p>;
  }
  if (exams.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = exams.data.status;
  if (exams.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  if (exams.data.data.length === 0) {
    return (
      <section>
        <h2>Exams</h2>
        <p>No exams yet. Import one with server import-exam.</p>
      </section>
    );
  }
  return (
    <section>
      <h2>Exams</h2>
      <table>
        <thead>
          <tr>
            <th>Exam</th>
            <th>Level</th>
            <th>Sections</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>
          {exams.data.data.map((exam) => (
            <tr key={exam.id}>
              <td>
                <Link to="/teacher/exams/$examId" params={{ examId: String(exam.id) }}>
                  {exam.title}
                </Link>
              </td>
              <td>{LEVEL_NAMES[exam.level]}</td>
              <td>{exam.sections}</td>
              <td>{exam.status === "draft" ? "Draft: preview and publish" : "Published"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
