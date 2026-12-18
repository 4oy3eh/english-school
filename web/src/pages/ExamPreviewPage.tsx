import { useQueryClient } from "@tanstack/react-query";
import { Link, useParams } from "@tanstack/react-router";
import { useState } from "react";
import {
  type Exam,
  getGetExamQueryKey,
  getListExamsQueryKey,
  useGetExam,
  usePublishExam,
} from "../api/generated/api.ts";
import { ExamSection } from "../exam/ExamSection.tsx";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { StartLesson } from "../lesson/StartLesson.tsx";
import { ServerProblem } from "./ServerProblem.tsx";

/**
 * The teacher's preview of one exam: every section as students will see
 * it, plus the answers. The teacher jumps between sections and publishes a
 * draft once it is checked.
 */
export function ExamPreviewPage() {
  const { examId } = useParams({ from: "/teacher/exams/$examId" });
  const exam = useGetExam(Number(examId));

  if (exam.isPending) {
    return <p>Loading…</p>;
  }
  if (exam.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = exam.data.status;
  if (exam.data.status !== 200) {
    return status === 404 ? (
      <p role="alert">There is no such exam.</p>
    ) : (
      <ServerProblem status={status} forRole="teacher" />
    );
  }
  return <Preview exam={exam.data.data} />;
}

/** The exam's header, the section list and the chosen section. */
function Preview({ exam }: { exam: Exam }) {
  const [index, setIndex] = useState(0);
  const section = exam.sections[index];
  return (
    <section>
      <p>
        <Link to="/teacher/exams">All exams</Link>
      </p>
      <h2>
        {exam.title} ({LEVEL_NAMES[exam.level]})
      </h2>
      {exam.status === "draft" ? (
        <PublishButton examId={exam.id} />
      ) : (
        <StartLesson examId={exam.id} />
      )}
      <div className="exam-layout">
        <nav aria-label="Sections">
          <ol>
            {exam.sections.map((each, position) => (
              <li key={each.id}>
                <button
                  type="button"
                  aria-current={position === index ? "true" : undefined}
                  onClick={() => setIndex(position)}
                >
                  {each.title}
                </button>
              </li>
            ))}
          </ol>
        </nav>
        {section ? (
          <ExamSection key={section.id} examId={exam.id} section={section} showAnswers />
        ) : null}
      </div>
    </section>
  );
}

/** Publishes the draft; students can get it from then on. */
function PublishButton({ examId }: { examId: number }) {
  const queryClient = useQueryClient();
  const publish = usePublishExam({
    mutation: {
      onSuccess: async () => {
        await queryClient.invalidateQueries({ queryKey: getGetExamQueryKey(examId) });
        await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
      },
    },
  });
  const failed = publish.isError || (publish.data !== undefined && publish.data.status !== 204);
  return (
    <p>
      Draft: students cannot get it yet. Check every section, then{" "}
      <button
        type="button"
        disabled={publish.isPending}
        onClick={() => publish.mutate({ id: examId })}
      >
        Publish
      </button>
      {failed ? <span role="alert"> Publishing failed. Reload the page.</span> : null}
    </p>
  );
}
