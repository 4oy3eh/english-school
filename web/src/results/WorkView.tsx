import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Info, PenLine } from "lucide-react";
import { useState } from "react";
import { Problem } from "@/components/states/Problem";
import {
  type Work,
  type WorkMark,
  askAi,
  clearMark,
  clearSubscale,
  getGetWorkQueryKey,
  getListAssignmentsQueryKey,
  getListResultsQueryKey,
  pickTask,
  setMark,
  setSubscale,
} from "../api/generated/api.ts";
import { type Answering, ExamSection } from "../exam/ExamSection.tsx";
import { PAPER_NAMES } from "../exam/papers.ts";
import { SectionNav } from "../exam/SectionNav.tsx";
import { Behaviour } from "./Behaviour.tsx";
import { FeedbackBlock } from "./FeedbackBlock.tsx";
import { type MarkChange, MarkPanel, type Marking } from "./MarkPanel.tsx";
import { SkillsTable } from "./SkillsTable.tsx";

/** Which test and student a work belongs to. */
interface WorkOf {
  /** Test id. */
  testId: number;
  /** The student's id. */
  studentId: number;
}

/**
 * A student's work: the marks by skill with the Cambridge scale, the
 * feedback by skill, the behaviour during the test, the sections of the papers sat as the student saw them, with the key, the student's answers (read only) and under each
 * item its marks and the teacher's controls. While the student answers
 * again, the answers show without marks.
 */
export function WorkView({ work, of }: { work: Work; of: WorkOf }) {
  const { t } = useLingui();
  const [index, setIndex] = useState(0);
  const marking = useMarking(work, of);
  const section = work.sections[index];
  const answers = new Map(work.answers.map((answer) => [answer.item_id, answer.answer]));
  const marks = new Map(work.marks.map((mark) => [mark.item_id, mark]));
  const answering: Answering = {
    valueOf: (itemId) => answers.get(itemId) ?? "",
    onAnswer: () => undefined,
    disabled: true,
    openTasks: true,
    readOnly: true,
  };
  return (
    <div className="flex flex-col gap-6">
      <WorkSummary work={work} />
      {work.marked ? <SkillsTable skills={work.skills} scale={work.scale ?? null} /> : null}
      {work.feedback ? <FeedbackBlock feedback={work.feedback} of={of} /> : null}
      <Behaviour testId={of.testId} studentId={of.studentId} sections={work.sections} />
      <div className="flex flex-col gap-6 md:flex-row md:items-start">
        <div className="md:w-56 md:shrink-0">
          <SectionNav
            label={t`Sections`}
            titles={work.sections.map((each) => ({
              id: each.id,
              title: each.title,
              group: PAPER_NAMES[each.paper],
              toMark: each.items.some((item) => waitsForMarks(marks.get(item.id))),
            }))}
            current={index}
            onPick={setIndex}
          />
        </div>
        {/* The student's theme inside the teacher's page (docs/DESIGN.md). */}
        <div data-theme="student" className="min-w-0 flex-1 rounded-xl border bg-background p-4">
          {section ? (
            <ExamSection
              key={section.id}
              examId={work.exam_id}
              section={section}
              showAnswers
              answering={answering}
              itemExtra={(itemId) => {
                const mark = marks.get(itemId);
                return mark ? <MarkPanel mark={mark} marking={marking} /> : null;
              }}
            />
          ) : null}
        </div>
      </div>
    </div>
  );
}

/** Whether an item's marks count and are still to be given by the teacher. */
function waitsForMarks(mark: WorkMark | undefined): boolean {
  return (
    mark !== undefined &&
    (mark.awarded === null || mark.awarded === undefined) &&
    mark.choice !== "extra" &&
    mark.choice !== "unchosen"
  );
}

/** How many tasks wait for the teacher, or that the student answers; the marks are in the table below. */
function WorkSummary({ work }: { work: Work }) {
  if (!work.marked) {
    return (
      <p role="note" className="flex items-center gap-2">
        <Info aria-hidden className="size-4 shrink-0 text-muted-foreground" />
        <Trans>The student is answering. The marks come once the time stops.</Trans>
      </p>
    );
  }
  const waiting = work.skills.reduce((sum, skill) => sum + skill.waiting, 0);
  if (waiting === 0) {
    return null;
  }
  return (
    <p className="flex items-center gap-2">
      <PenLine aria-hidden className="size-4 shrink-0 text-warning" />
      <Plural
        value={waiting}
        one="# task waits for your marks"
        other="# tasks wait for your marks"
      />
    </p>
  );
}

/** Sends the teacher's changes; the answer replaces the work on the page. */
function useMarking(work: Work, of: WorkOf): Marking {
  const queryClient = useQueryClient();
  const change = useMutation({
    mutationFn: (next: MarkChange) => {
      switch (next.kind) {
        case "set":
          return setMark(of.testId, of.studentId, next.itemId, { awarded: next.awarded });
        case "clear":
          return clearMark(of.testId, of.studentId, next.itemId);
        case "pick":
          return pickTask(of.testId, of.studentId, next.itemId);
        case "subscale":
          return next.mark === null
            ? clearSubscale(of.testId, of.studentId, next.itemId, next.name)
            : setSubscale(of.testId, of.studentId, next.itemId, next.name, { mark: next.mark });
        case "ask":
          return askAi(of.testId, of.studentId, next.itemId);
      }
    },
    onSuccess: (response) => {
      if (response.status === 200) {
        queryClient.setQueryData(getGetWorkQueryKey(of.testId, of.studentId), response);
        // Not awaited: the change is done once the work is replaced. Awaiting
        // the lists' refetch kept it pending, and a click on the next mark
        // during that refetch was dropped ("one change at a time").
        void queryClient.invalidateQueries({ queryKey: getListResultsQueryKey(of.testId) });
        void queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
      }
    },
  });
  const status = change.data?.status;
  const failed = change.isError || (status !== undefined && status !== 200);
  const gaps = new Set(
    work.sections
      .flatMap((section) => section.items)
      .filter((item) => item.item.item_type === "gap_fill")
      .map((item) => item.id),
  );
  const writing = new Map(work.writing.map((each) => [each.item_id, each]));
  return {
    editable: work.marked,
    writingOf: (itemId) => writing.get(itemId),
    // One change at a time; the buttons stay enabled, so focus stays on them.
    change: (next) => {
      if (!change.isPending) {
        change.mutate(next);
      }
    },
    keyAnswerOf: (mark) => {
      const answer = work.answers.find((each) => each.item_id === mark.item_id)?.answer ?? "";
      const markedDown =
        mark.by_key !== null && mark.by_key !== undefined && mark.by_key < mark.max;
      return gaps.has(mark.item_id) && markedDown && answer.trim() !== ""
        ? { ...of, examId: work.exam_id, itemId: mark.item_id, answer }
        : null;
    },
    problemOf: (itemId) =>
      failed && change.variables?.itemId === itemId ? (
        <Problem>
          {status === 409 ? (
            <Trans>The student is answering again. Reload the page once they hand in.</Trans>
          ) : (
            <Trans>The mark was not saved. Reload the page.</Trans>
          )}
        </Problem>
      ) : null,
  };
}
