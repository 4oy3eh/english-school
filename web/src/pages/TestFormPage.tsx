import { Trans } from "@lingui/react/macro";
import { useParams } from "@tanstack/react-router";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import {
  type ExamOption,
  useListAssignments,
  useListExamOptions,
  useListGroups,
  useListStudents,
} from "../api/generated/api.ts";
import { TestForm } from "../assignments/TestForm.tsx";
import { TestBreadcrumb, TestHeader } from "../results/TestHeader.tsx";
import { NotFound } from "../shell/frames.tsx";

/** Everything the form needs, or the state to show instead. */
function useFormData() {
  const exams = useListExamOptions();
  const students = useListStudents();
  const groups = useListGroups();
  const tests = useListAssignments();
  const queries = [exams, students, groups, tests];
  if (queries.some((query) => query.isPending)) {
    return { state: <Loading /> };
  }
  if (queries.some((query) => query.isError)) {
    return { state: <Unreachable /> };
  }
  const refused = queries.find((query) => query.data !== undefined && query.data.status !== 200);
  if (refused?.data !== undefined) {
    const status: number = refused.data.status;
    return { state: <ServerProblem status={status} forRole="teacher" /> };
  }
  if (
    exams.data?.status !== 200 ||
    students.data?.status !== 200 ||
    groups.data?.status !== 200 ||
    tests.data?.status !== 200
  ) {
    return { state: <Loading /> };
  }
  const options: Record<string, ExamOption> = {};
  for (const exam of exams.data.data) {
    options[String(exam.id)] = exam;
  }
  return {
    data: {
      exams: options,
      students: students.data.data,
      groups: groups.data.data,
      tests: tests.data.data,
    },
  };
}

/** A new test (`/teacher/tests/new`). */
export function NewTestPage() {
  const loaded = useFormData();
  if (loaded.data === undefined) {
    return loaded.state;
  }
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <TestBreadcrumb trail={[]} current={<Trans>New test</Trans>} />
        <h1 className="text-2xl font-semibold">
          <Trans>New test</Trans>
        </h1>
      </div>
      <TestForm
        exams={loaded.data.exams}
        students={loaded.data.students}
        groups={loaded.data.groups}
      />
    </div>
  );
}

/** A saved test (`/teacher/tests/$testId`): its form with what it holds. */
export function EditTestPage() {
  const { testId } = useParams({ from: "/app/teacher/tests/$testId" });
  const loaded = useFormData();
  if (loaded.data === undefined) {
    return loaded.state;
  }
  const test = loaded.data.tests.find((each) => String(each.id) === testId);
  if (test === undefined) {
    return <NotFound />;
  }
  return (
    <div className="flex flex-col gap-6">
      <TestHeader testId={test.id} title={test.title} current="test" />
      {loaded.data.exams[String(test.exam_id)] === undefined ? (
        <Problem>
          <Trans>
            Its exam is not published any more. Publish it again or choose another exam.
          </Trans>
        </Problem>
      ) : null}
      <TestForm
        key={test.id}
        test={test}
        exams={loaded.data.exams}
        students={loaded.data.students}
        groups={loaded.data.groups}
      />
    </div>
  );
}
