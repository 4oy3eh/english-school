import { Trans } from "@lingui/react/macro";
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
import { usePageAnswers } from "../exam/usePageAnswers.ts";
import { FootStrip, PartNav } from "../exam/PartNav.tsx";
import { PaperMinutesForm } from "../exam/PaperMinutesForm.tsx";
import type { QuestionMarks } from "../exam/QuestionButtons.tsx";
import { useScreens } from "../exam/useScreens.ts";
import { UnpublishDialog } from "../bank/ExamDialogs.tsx";
import { StartLesson } from "../lesson/StartLesson.tsx";
import { ApprovedExplanation } from "../explanations/ApprovedExplanation.tsx";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";

/**
 * The teacher's preview of one exam's current version: every part as
 * students will see it in the runner (the same strip of parts, a screen
 * at a time), plus the answers. The teacher starts a lesson on the
 * published version and publishes a draft once it is checked. An item
 * with an approved explanation shows it under the item.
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

/** The exam's header, its tools, then what the student sees. */
function Preview({ exam }: { exam: Exam }) {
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
      <section aria-labelledby="student-view" className="flex min-w-0 flex-col gap-2">
        <p id="student-view" className="text-muted-foreground">
          <Trans>What the student sees</Trans>
        </p>
        {/*
          The student's theme inside the teacher's page (docs/DESIGN.md),
          under a rule rather than in a card: the part's own panels (the
          word pool) are cards, and cards are not nested.
        */}
        <div data-theme="student" className="border-t bg-background pt-4">
          <StudentScreens exam={exam} />
        </div>
      </section>
    </div>
  );
}

/** No question is flagged in the preview: flags are the student's own. */
const NO_FLAGS: ReadonlySet<number> = new Set();

/**
 * The exam a screen at a time, as the runner shows it: the strip of parts
 * and the questions over the screen, the strip again at its foot, a part
 * repeating the text before it under that text. The answers and the
 * approved explanations are added; answers typed stay on the page.
 */
function StudentScreens({ exam }: { exam: Exam }) {
  const [current, setCurrent] = useState(0);
  const answers = usePageAnswers();
  const explanations = useApprovedExplanations(exam.id);
  const screens = useScreens(exam.sections, current);
  const marks: QuestionMarks = {
    answered: (itemId) => answers.valueOf(itemId) !== "",
    flags: NO_FLAGS,
  };
  const toScreen = (screen: number) => setCurrent(screens.firstPart(screen));
  return (
    <div className="flex flex-col gap-6">
      <PartNav screens={screens} marks={marks} onScreen={toScreen} onQuestion={toQuestion} />
      {screens.parts.map((section) => (
        <ExamSection
          key={section.id}
          examId={exam.id}
          section={section}
          showAnswers
          answering={answers}
          itemExtra={(itemId) => <ApprovedExplanation explanation={explanations.get(itemId)} />}
        />
      ))}
      <FootStrip screens={screens} marks={marks} onScreen={toScreen} />
    </div>
  );
}

/** Scrolls to a question of the screen shown and moves the focus there. */
function toQuestion(itemId: number) {
  const question = document.getElementById(`question-${itemId}`);
  question?.scrollIntoView(true);
  question?.focus({ preventScroll: true });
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
