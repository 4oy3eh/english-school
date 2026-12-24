import { Trans, useLingui } from "@lingui/react/macro";
import { useParams } from "@tanstack/react-router";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import {
  type Exam,
  type ItemExplanation,
  useExamExplanations,
  useGetExam,
} from "../api/generated/api.ts";
import { PublishDraft } from "../editor/VersionBar.tsx";
import { ExamHeader } from "../exam/ExamHeader.tsx";
import { ExamSection } from "../exam/ExamSection.tsx";
import { SectionNav } from "../exam/SectionNav.tsx";
import { PaperMinutesForm } from "../exam/PaperMinutesForm.tsx";
import { PAPER_NAMES } from "../exam/papers.ts";
import { UnpublishDialog } from "../bank/ExamDialogs.tsx";
import { StartLesson } from "../lesson/StartLesson.tsx";
import { ApprovedExplanation } from "../explanations/ApprovedExplanation.tsx";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";

/**
 * The teacher's preview of one exam's current version: every section as
 * students will see it, plus the answers. The teacher jumps between
 * sections, starts a lesson on the published version and publishes a
 * draft once it is checked. An item with an approved explanation shows it
 * under the item.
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

/** The exam's header, the section list and the chosen section. */
function Preview({ exam }: { exam: Exam }) {
  const { t } = useLingui();
  const [index, setIndex] = useState(0);
  const section = exam.sections[index];
  const explanations = useApprovedExplanations(exam.id);
  return (
    <div className="flex flex-col gap-6">
      <ExamHeader exam={exam} current="preview" />
      {exam.status === "published" ? (
        <>
          <StartLesson examId={exam.id} papers={exam.papers} />
          <UnpublishButton exam={exam} />
        </>
      ) : null}
      {exam.state === "draft" || exam.status === "draft" ? <PublishDraft exam={exam} /> : null}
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
              <ExamSection
                key={section.id}
                examId={exam.id}
                section={section}
                showAnswers
                itemExtra={(itemId) => (
                  <ApprovedExplanation explanation={explanations.get(itemId)} />
                )}
              />
            ) : null}
          </div>
        </section>
      </div>
    </div>
  );
}

/**
 * The approved explanations of the exam's items by item; none while they
 * load or when they cannot be read: the preview works without them.
 */
function useApprovedExplanations(examId: number): ReadonlyMap<number, ItemExplanation> {
  const explanations = useExamExplanations(examId);
  const list = explanations.data?.status === 200 ? explanations.data.data : [];
  return new Map(list.map((each) => [each.item_id, each]));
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
