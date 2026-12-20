import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, useParams } from "@tanstack/react-router";
import { ArrowLeft } from "lucide-react";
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
import { StartLesson } from "../lesson/StartLesson.tsx";
import { Loading, Problem, ServerProblem, Unreachable } from "./ServerProblem.tsx";

/**
 * The teacher's preview of one exam: every section as students will see
 * it, plus the answers. The teacher jumps between sections and publishes a
 * draft once it is checked.
 */
export function ExamPreviewPage() {
  const { examId } = useParams({ from: "/teacher/exams/$examId" });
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

/** The exam's header, the section list and the chosen section. */
function Preview({ exam }: { exam: Exam }) {
  const { t } = useLingui();
  const [index, setIndex] = useState(0);
  const section = exam.sections[index];
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <Link
          to="/teacher/exams"
          className="inline-flex w-fit items-center gap-1 text-primary underline-offset-4 hover:underline"
        >
          <ArrowLeft aria-hidden className="size-4" />
          <Trans>All exams</Trans>
        </Link>
        <h1 className="text-2xl font-semibold">{exam.title}</h1>
        <Badge variant="outline">{LEVEL_NAMES[exam.level]}</Badge>
      </div>
      {exam.status === "draft" ? (
        <PublishButton examId={exam.id} />
      ) : (
        <StartLesson examId={exam.id} />
      )}
      <div className="flex flex-col gap-6 md:flex-row md:items-start">
        <div className="md:w-56 md:shrink-0">
          <SectionNav
            label={t`Sections`}
            titles={exam.sections.map((each) => ({ id: each.id, title: each.title }))}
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
