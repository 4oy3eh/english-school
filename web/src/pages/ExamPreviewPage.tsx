import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, useParams } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  type Exam,
  getGetExamQueryKey,
  getListExamsQueryKey,
  useGetExam,
  usePublishExam,
} from "../api/generated/api.ts";
import { ExamSection } from "../exam/ExamSection.tsx";
import { SectionNav } from "../exam/SectionNav.tsx";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { PaperMinutesForm } from "../exam/PaperMinutesForm.tsx";
import { PAPER_NAMES } from "../exam/papers.ts";
import { UnpublishDialog } from "../bank/ExamDialogs.tsx";
import { StartLesson } from "../lesson/StartLesson.tsx";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";

/**
 * The teacher's preview of one exam: every section as students will see
 * it, plus the answers. The teacher jumps between sections and publishes a
 * draft once it is checked.
 */
export function ExamPreviewPage() {
  const { examId } = useParams({ from: "/app/teacher/exams/$examId" });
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
  return <Preview exam={exam.data.data} />;
}

/** Where the exam sits: the exam bank, then this exam (the current page). */
function ExamBreadcrumb({ title }: { title: string }) {
  const { t } = useLingui();
  return (
    <nav aria-label={t`Breadcrumb`}>
      <ol className="flex flex-wrap items-center gap-1 text-muted-foreground">
        <li>
          <Link to="/teacher/exams" className="text-primary underline-offset-4 hover:underline">
            <Trans>Exams</Trans>
          </Link>
        </li>
        <li aria-hidden>
          <ChevronRight className="size-4" />
        </li>
        <li aria-current="page" className="text-foreground">
          {title}
        </li>
      </ol>
    </nav>
  );
}

/** The exam's header, the section list and the chosen section. */
function Preview({ exam }: { exam: Exam }) {
  const { t } = useLingui();
  const [index, setIndex] = useState(0);
  const section = exam.sections[index];
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <ExamBreadcrumb title={exam.title} />
        <h1 className="text-2xl font-semibold">{exam.title}</h1>
        <div className="flex flex-wrap gap-2">
          <Badge variant="outline">{LEVEL_NAMES[exam.level]}</Badge>
          {exam.year == null ? null : <Badge variant="outline">{exam.year}</Badge>}
        </div>
      </div>
      {exam.status === "draft" ? (
        <PublishButton examId={exam.id} />
      ) : (
        <>
          <StartLesson examId={exam.id} />
          <UnpublishButton exam={exam} />
        </>
      )}
      <PaperMinutesForm examId={exam.id} papers={exam.papers} />
      <div className="flex flex-col gap-6 md:flex-row md:items-start">
        <div className="md:w-56 md:shrink-0">
          <SectionNav
            label={t`Sections`}
            titles={exam.sections.map((each) => ({
              id: each.id,
              title: each.title,
              group: PAPER_NAMES[each.paper],
            }))}
            current={index}
            onPick={setIndex}
          />
        </div>
        <section aria-labelledby="student-view" className="flex min-w-0 flex-1 flex-col gap-2">
          <p id="student-view" className="text-muted-foreground">
            <Trans>What the student sees</Trans>
          </p>
          {/* The student's theme inside the teacher's page (docs/DESIGN.md). */}
          <div data-theme="student" className="rounded-xl border bg-background p-4">
            {section ? (
              <ExamSection key={section.id} examId={exam.id} section={section} showAnswers />
            ) : null}
          </div>
        </section>
      </div>
    </div>
  );
}

/** Takes the published exam back to the drafts, after asking. */
function UnpublishButton({ exam }: { exam: Exam }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between">
      <p>
        <Trans>Published: lessons can start on it.</Trans>
      </p>
      <Button type="button" variant="outline" onClick={() => setOpen(true)}>
        <Trans>Unpublish</Trans>
      </Button>
      <UnpublishDialog exam={exam} open={open} onOpenChange={setOpen} />
    </div>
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
    <div className="flex flex-col gap-2">
      <div className="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between">
        <p>
          <Trans>Draft: students cannot get it yet. Check every section, then publish it.</Trans>
        </p>
        <Button
          type="button"
          disabled={publish.isPending}
          onClick={() => publish.mutate({ id: examId })}
        >
          <Trans>Publish</Trans>
        </Button>
      </div>
      {failed ? (
        <Problem>
          <Trans>Publishing failed. Reload the page.</Trans>
        </Problem>
      ) : null}
    </div>
  );
}
