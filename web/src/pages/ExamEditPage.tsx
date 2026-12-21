import { Trans } from "@lingui/react/macro";
import { useParams } from "@tanstack/react-router";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { useGetExam } from "../api/generated/api.ts";
import { ExamEditor } from "../editor/ExamEditor.tsx";
import { StartEditing } from "../editor/VersionBar.tsx";
import { ExamHeader } from "../exam/ExamHeader.tsx";

/**
 * The editor of one exam. A draft is edited in place; a published or
 * retired version is never changed, so the page offers to edit it as a
 * new draft first.
 */
export function ExamEditPage() {
  const { examId } = useParams({ from: "/app/teacher/exams/$examId/edit" });
  const exam = useGetExam(Number(examId));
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
        <Trans>There is no such exam.</Trans>
      </Problem>
    ) : (
      <ServerProblem status={status} forRole="teacher" />
    );
  }
  const loaded = exam.data.data;
  return (
    <div className="flex flex-col gap-6">
      <ExamHeader exam={loaded} current="edit" />
      {loaded.state === "draft" ? (
        <ExamEditor key={`${loaded.id}-${loaded.version}`} exam={loaded} />
      ) : (
        <StartEditing exam={loaded} />
      )}
    </div>
  );
}
