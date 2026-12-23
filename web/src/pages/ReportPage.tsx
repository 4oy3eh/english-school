import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { Link, useParams } from "@tanstack/react-router";
import { useEffect } from "react";
import { ArrowLeft, Info, Printer } from "lucide-react";
import { cn } from "cn";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  type Assignment,
  type StudentResult,
  type Work,
  useGetWork,
  useListAssignments,
  useListResults,
} from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { longDate } from "../i18n/dates.ts";
import { PAPER_NAMES } from "../exam/papers.ts";
import { LanguagePicker } from "../i18n/LanguagePicker.tsx";
import { FeedbackReport } from "../results/FeedbackReport.tsx";
import { SkillsTable } from "../results/SkillsTable.tsx";
import { WritingReport } from "../results/WritingReport.tsx";
import { NotFound } from "../shell/frames.tsx";

/** The route of the report. */
const FROM = "/print/teacher/tests/$testId/results/$studentId/report";

/**
 * A student's report on one test (`/teacher/tests/$testId/results/$studentId/report`),
 * an A4 page for the student and the parents: the marks by skill with the
 * Cambridge scale, the feedback by skill the teacher approved, and the
 * writing with its marks. Printed by the browser;
 * the bar on top and the notes for the teacher stay off the paper.
 */
export function ReportPage() {
  const { testId, studentId } = useParams({ from: FROM });
  const of = { testId: Number(testId), studentId: Number(studentId) };
  const tests = useListAssignments();
  const results = useListResults(of.testId);
  const work = useGetWork(of.testId, of.studentId);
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
      <ReportBar testId={of.testId} studentId={of.studentId} />
      <TeacherNote work={work.data.data} student={student} />
      <Report test={test} student={student} work={work.data.data} />
    </div>
  );
}

/** Back to the work, print, the language; never printed. */
function ReportBar({ testId, studentId }: { testId: number; studentId: number }) {
  return (
    <div className="flex flex-wrap items-center gap-2 print:hidden">
      <Link
        to="/teacher/tests/$testId/results/$studentId"
        params={{ testId: String(testId), studentId: String(studentId) }}
        className={cn(buttonVariants({ variant: "outline" }))}
      >
        <ArrowLeft aria-hidden />
        <Trans>Back to the work</Trans>
      </Link>
      <Button onClick={() => window.print()}>
        <Printer aria-hidden />
        <Trans>Print</Trans>
      </Button>
      <div className="ms-auto">
        <LanguagePicker />
      </div>
    </div>
  );
}

/** What the teacher should know before printing; never printed. */
function TeacherNote({ work, student }: { work: Work; student: StudentResult }) {
  const unapproved =
    work.feedback !== null && work.feedback !== undefined && !work.feedback.approved;
  if (work.marked && student.waiting === 0 && !unapproved) {
    return null;
  }
  return (
    <p role="note" className="flex items-center gap-2 print:hidden">
      <Info aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      {!work.marked ? (
        <Trans>The student is answering. The marks come once the time stops.</Trans>
      ) : student.waiting > 0 ? (
        <Plural
          value={student.waiting}
          one="# task waits for your marks: mark it before printing."
          other="# tasks wait for your marks: mark them before printing."
        />
      ) : (
        <Trans>
          The feedback by skill is not approved, so the report leaves it out. Approve it on the
          work's page.
        </Trans>
      )}
    </p>
  );
}

/** The report as printed. */
function Report({ test, student, work }: { test: Assignment; student: StudentResult; work: Work }) {
  const { i18n, t } = useLingui();
  const name = student.username;
  const testTitle = test.title;
  usePageTitle(t`Report: ${name}, ${testTitle}`);
  const stopped = student.stopped_at ? new Date(student.stopped_at) : undefined;
  const date = stopped ? longDate(stopped, i18n.locale) : undefined;
  const papers = test.papers.map((paper) => PAPER_NAMES[paper]).join(", ");
  const level = LEVEL_NAMES[work.level];
  return (
    <article className="flex flex-col gap-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold">{student.username}</h1>
        <p>
          <Trans>
            {test.title}: {test.exam_title} ({level})
          </Trans>
        </p>
        <p className="text-muted-foreground">
          {date ? (
            <Trans>
              Finished {date} · Papers: {papers}
            </Trans>
          ) : (
            <Trans>Papers: {papers}</Trans>
          )}
        </p>
      </header>
      {work.marked ? (
        <section className="flex flex-col gap-2 break-inside-avoid">
          <h2 className="text-xl font-semibold">
            <Trans>Marks by skill</Trans>
          </h2>
          <SkillsTable skills={work.skills} scale={work.scale ?? null} />
        </section>
      ) : null}
      <FeedbackReport work={work} />
      <WritingReport work={work} />
    </article>
  );
}

/**
 * Sets the browser's title while the page shows, so "Save as PDF" offers a
 * file named for the student and the test; the old title comes back after.
 */
function usePageTitle(title: string) {
  useEffect(() => {
    const before = document.title;
    document.title = title;
    return () => {
      document.title = before;
    };
  }, [title]);
}
