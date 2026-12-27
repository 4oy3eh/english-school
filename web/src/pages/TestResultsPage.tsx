import { Trans } from "@lingui/react/macro";
import { Link, useParams } from "@tanstack/react-router";
import { Download, Printer, Users } from "lucide-react";
import { cn } from "cn";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { buttonVariants } from "@/components/ui/button";
import {
  getResultsCsvUrl,
  useGetWork,
  useListAssignments,
  useListResults,
} from "../api/generated/api.ts";
import { KeyProposals } from "../results/KeyProposals.tsx";
import { ResultsTable } from "../results/ResultsTable.tsx";
import { TestBreadcrumb, TestHeader } from "../results/TestHeader.tsx";
import { WorkView } from "../results/WorkView.tsx";
import { NotFound } from "../shell/frames.tsx";

/**
 * A test's results (`/teacher/tests/$testId/results`): the answers Claude
 * proposes for the key while any waits, a row per student, the work that
 * waits for the teacher first, and the results as CSV.
 */
export function TestResultsPage() {
  const { testId } = useParams({ from: "/app/teacher/tests/$testId/results" });
  const id = Number(testId);
  const tests = useListAssignments();
  const results = useListResults(id);
  if (tests.isPending || results.isPending) {
    return <Loading />;
  }
  if (tests.isError || results.isError) {
    return <Unreachable />;
  }
  const status: number = results.data.status;
  if (results.data.status === 404) {
    return <NotFound />;
  }
  if (tests.data.status !== 200 || results.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  const test = tests.data.data.find((each) => each.id === id);
  if (test === undefined) {
    return <NotFound />;
  }
  return (
    <div className="flex flex-col gap-6">
      <TestHeader testId={id} title={test.title} current="results" />
      {results.data.data.length === 0 ? (
        <EmptyState
          icon={Users}
          title={<Trans>No students in this test.</Trans>}
          next={<Trans>Choose its students on the “Test” tab.</Trans>}
        />
      ) : (
        <>
          <KeyProposals testId={id} />
          <div>
            <a
              href={getResultsCsvUrl(id)}
              download
              className={cn(buttonVariants({ variant: "outline" }))}
            >
              <Download aria-hidden />
              <Trans>Download as CSV</Trans>
            </a>
          </div>
          <ResultsTable testId={id} results={results.data.data} />
        </>
      )}
    </div>
  );
}

/** How often a work whose writing the AI is marking is read again. */
const AI_REFRESH_MS = 10_000;

/**
 * One student's work at a test (`/teacher/tests/$testId/results/$studentId`):
 * the answers beside the key, the marks and the teacher's changes, and a
 * link to the report to print.
 */
export function StudentWorkPage() {
  const { testId, studentId } = useParams({
    from: "/app/teacher/tests/$testId/results/$studentId",
  });
  const of = { testId: Number(testId), studentId: Number(studentId) };
  const tests = useListAssignments();
  const results = useListResults(of.testId);
  const work = useGetWork(of.testId, of.studentId, {
    query: {
      // While the AI marks a text or writes the feedback, it comes in by itself.
      refetchInterval: (query) => {
        const data = query.state.data;
        const waits = (ai: string | undefined) => ai === "queued" || ai === "working";
        const marking =
          data?.status === 200 &&
          (data.data.writing.some((each) => waits(each.ai)) || waits(data.data.feedback?.ai));
        return marking ? AI_REFRESH_MS : false;
      },
    },
  });
  const queries = [tests, results, work];
  if (queries.some((query) => query.isPending)) {
    return <Loading />;
  }
  if (queries.some((query) => query.isError)) {
    return <Unreachable />;
  }
  if (work.data?.status === 404) {
    return (
      <Problem>
        <Trans>This student has not started the test.</Trans>
      </Problem>
    );
  }
  if (tests.data?.status !== 200 || results.data?.status !== 200 || work.data?.status !== 200) {
    const refused = queries.find((query) => query.data !== undefined && query.data.status !== 200);
    const status: number = refused?.data?.status ?? 500;
    return <ServerProblem status={status} forRole="teacher" />;
  }
  const test = tests.data.data.find((each) => each.id === of.testId);
  const student = results.data.data.find((each) => each.student_id === of.studentId);
  if (test === undefined || student === undefined) {
    return <NotFound />;
  }
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <TestBreadcrumb
          trail={[
            { label: test.title, testId: of.testId },
            { label: <Trans>Results</Trans>, testId: of.testId, results: true },
          ]}
          current={student.username}
        />
        <h1 className="text-2xl font-semibold">{student.username}</h1>
        <p className="text-muted-foreground">{test.title}</p>
        <div>
          <Link
            to="/teacher/tests/$testId/results/$studentId/report"
            params={{ testId, studentId }}
            className={cn(buttonVariants({ variant: "outline" }))}
          >
            <Printer aria-hidden />
            <Trans>Print the report</Trans>
          </Link>
        </div>
      </div>
      <WorkView work={work.data.data} of={of} />
    </div>
  );
}
