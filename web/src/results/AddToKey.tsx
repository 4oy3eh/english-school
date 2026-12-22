import { Plural, Trans } from "@lingui/react/macro";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { CircleCheck } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Button } from "@/components/ui/button";
import {
  type KeyRefusal,
  addToKey,
  getGetExamQueryKey,
  getGetWorkQueryKey,
  getListAssignmentsQueryKey,
  getListExamsQueryKey,
  getListResultsQueryKey,
} from "../api/generated/api.ts";

/** The answer to a gap and where it was given. */
export interface KeyAnswer {
  /** Test id. */
  testId: number;
  /** The student's id. */
  studentId: number;
  /** The exam of the test. */
  examId: number;
  /** The gap. */
  itemId: number;
  /** The student's answer. */
  answer: string;
}

/**
 * "Add this answer to the key" under a gap the key marked down: asks
 * first (the exam is published again, other students' marks change),
 * then says how many other students it counted for.
 */
export function AddToKey({ of }: { of: KeyAnswer }) {
  const [open, setOpen] = useState(false);
  const add = useAddToKey(of, () => setOpen(false));
  const others = add.data?.status === 200 ? add.data.data.others : null;
  const answer = of.answer.trim();
  return (
    <>
      {others === null ? (
        <Button
          type="button"
          variant="outline"
          // A long translation wraps instead of leaving the panel on a phone.
          className="h-auto min-h-11 max-w-full py-2 whitespace-normal"
          onClick={() => setOpen(true)}
        >
          <Trans>Add this answer to the key</Trans>
        </Button>
      ) : (
        <output className="flex items-start gap-1">
          <CircleCheck aria-hidden className="mt-1 size-4 shrink-0 text-success" />
          <span>
            <Trans>In the key and published.</Trans>{" "}
            {others > 0 ? (
              <Plural
                value={others}
                one="Also counted for # more student."
                other="Also counted for # more students."
              />
            ) : null}
          </span>
        </output>
      )}
      <ConfirmDialog
        open={open}
        onOpenChange={(next) => {
          add.reset();
          setOpen(next);
        }}
        title={<Trans>Add “{answer}” to the key?</Trans>}
        text={
          <Trans>
            The exam is published again with this answer, so tests from now on count it. Students of
            this test who gave the same answer get the mark. Changes waiting in the exam’s draft are
            published with it.
          </Trans>
        }
        keep={<Trans>Keep the key as it is</Trans>}
        act={<Trans>Add and publish</Trans>}
        variant="default"
        pending={add.isPending}
        problem={problemOf(add, of.examId)}
        onAct={() => add.mutate()}
      />
    </>
  );
}

/** Sends the answer; on success puts the work on the page and re-reads what it changed. */
function useAddToKey(of: KeyAnswer, onAdded: () => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => addToKey(of.testId, of.studentId, of.itemId),
    onSuccess: async (response) => {
      if (response.status !== 200) {
        return;
      }
      onAdded();
      const work = { data: response.data.work, status: 200 as const, headers: response.headers };
      queryClient.setQueryData(getGetWorkQueryKey(of.testId, of.studentId), work);
      await Promise.all(
        [
          getListResultsQueryKey(of.testId),
          getListAssignmentsQueryKey(),
          getListExamsQueryKey(),
          getGetExamQueryKey(of.examId),
        ].map((queryKey) => queryClient.invalidateQueries({ queryKey })),
      );
    },
  });
}

/** What went wrong with the last try, in the dialog; `null` when nothing did. */
function problemOf(add: ReturnType<typeof useAddToKey>, examId: number): ReactNode {
  const response = add.data;
  if (add.isError) {
    return <Trans>The answer was not added. Reload the page.</Trans>;
  }
  switch (response?.status) {
    case undefined:
    case 200:
      return null;
    case 409:
      return <Trans>The student is answering again. Reload the page once they hand in.</Trans>;
    case 422:
      return <RefusalText refusal={response.data} examId={examId} />;
    default:
      return <Trans>The answer was not added. Reload the page.</Trans>;
  }
}

/** Why the key did not take the answer, with the way to the editor where it helps. */
function RefusalText({ refusal, examId }: { refusal: KeyRefusal; examId: number }) {
  const editor = (
    <Link
      to="/teacher/exams/$examId/edit"
      params={{ examId: String(examId) }}
      className="font-medium underline underline-offset-4"
    >
      <Trans>Open the editor</Trans>
    </Link>
  );
  switch (refusal.code) {
    case "not_applicable":
      return <Trans>The key counts this answer already. Reload the page.</Trans>;
    case "not_in_draft":
      return (
        <>
          <Trans>This question is no longer in the exam’s draft. Add the answer there.</Trans>{" "}
          {editor}
        </>
      );
    case "draft_problems":
      return (
        <>
          <Trans>
            The exam’s draft has problems to fix before it is published. Fix them, then add the
            answer.
          </Trans>{" "}
          {editor}
        </>
      );
  }
}
