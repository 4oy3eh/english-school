import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Bot, CircleCheck } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type KeyProposal,
  type ProposalRefusal,
  type approveKeyProposalResponse,
  type rejectKeyProposalResponse,
  approveKeyProposal,
  rejectKeyProposal,
  useListKeyProposals,
} from "../api/generated/api.ts";
import { shortDate } from "../i18n/dates.ts";

/**
 * The answers Claude proposed for the key of test `testId` (step 5 of
 * `docs/MCP.md`), above the results table while any waits: each with its
 * question, the answer, the key, how many students gave it and Claude's
 * reason. "Add to the key" publishes the key and marks every student who
 * gave it, as "Add this answer to the key" does; "Reject" keeps the key.
 * Both ask first. Nothing when none waits.
 */
export function KeyProposals({ testId }: { testId: number }) {
  const proposals = useListKeyProposals(testId);
  const [done, setDone] = useState<ReactNode>(null);
  if (proposals.isPending) {
    return null;
  }
  if (proposals.isError || proposals.data.status !== 200) {
    return (
      <Problem>
        <Trans>Claude’s proposals for the key did not load. Reload the page.</Trans>
      </Problem>
    );
  }
  const waiting = proposals.data.data;
  if (waiting.length === 0 && done === null) {
    return null;
  }
  return (
    <section aria-labelledby="key-proposals" className="flex max-w-3xl flex-col gap-3">
      <h2 id="key-proposals" className="text-xl font-semibold">
        <Trans>Answers Claude proposes for the key</Trans>
      </h2>
      {waiting.length > 0 ? (
        <p className="text-muted-foreground">
          <Trans>
            Claude read the answers the key marked wrong and thinks these should count. The key
            changes only when you add one.
          </Trans>
        </p>
      ) : null}
      <output className="block">
        {done === null ? null : (
          <span className="flex items-start gap-1">
            <CircleCheck aria-hidden className="mt-1 size-4 shrink-0 text-success" />
            <span>{done}</span>
          </span>
        )}
      </output>
      {waiting.length > 0 ? (
        <ul className="flex flex-col gap-3">
          {waiting.map((proposal) => (
            <ProposalItem key={proposal.id} testId={testId} proposal={proposal} onDone={setDone} />
          ))}
        </ul>
      ) : null}
    </section>
  );
}

/** One proposal: where and what, Claude's reason, and the two outcomes. */
function ProposalItem({
  testId,
  proposal,
  onDone,
}: {
  testId: number;
  proposal: KeyProposal;
  onDone: (done: ReactNode) => void;
}) {
  const { i18n } = useLingui();
  // Closed while `null`; otherwise whether the question is to reject.
  const [rejecting, setRejecting] = useState<boolean | null>(null);
  const decide = useDecide(testId, proposal, (done) => {
    setRejecting(null);
    onDone(done);
  });
  const { section, number, answer, key, students } = proposal;
  const model = proposal.model_id;
  const when = shortDate(new Date(proposal.proposed_at), i18n.locale);
  return (
    <li className="flex flex-col gap-2 rounded-lg bg-muted p-3">
      <span className="flex items-center gap-1 font-medium">
        <Bot aria-hidden className="size-4 shrink-0" />
        <Trans>
          {section}, question {number}
        </Trans>
      </span>
      <p className="text-muted-foreground">{proposal.question}</p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
        <dt className="text-muted-foreground">
          <Trans>Answer</Trans>
        </dt>
        <dd className="font-medium break-words">
          <Trans>“{answer}”</Trans>
        </dd>
        <dt className="text-muted-foreground">
          <Trans>Key</Trans>
        </dt>
        <dd className="break-words">{key}</dd>
        <dt className="text-muted-foreground">
          <Trans>Students who gave it</Trans>
        </dt>
        <dd>{students}</dd>
      </dl>
      <p className="whitespace-pre-line">{proposal.reason}</p>
      <p className="text-sm text-muted-foreground">
        <Trans>
          Proposed by {model} on {when}.
        </Trans>
      </p>
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          className="h-auto min-h-11 max-w-full py-2 whitespace-normal"
          onClick={() => setRejecting(false)}
        >
          <Trans>Add to the key</Trans>
        </Button>
        <Button
          type="button"
          variant="ghost"
          className="h-auto min-h-11 max-w-full py-2 whitespace-normal"
          onClick={() => setRejecting(true)}
        >
          <Trans>Reject</Trans>
        </Button>
      </div>
      <ConfirmDialog
        open={rejecting !== null}
        onOpenChange={(open) => {
          decide.reset();
          setRejecting(open ? rejecting : null);
        }}
        title={
          rejecting === true ? (
            <Trans>Reject “{answer}”?</Trans>
          ) : (
            <Trans>Add “{answer}” to the key?</Trans>
          )
        }
        text={rejecting === true ? <RejectText /> : <ApproveText students={students} />}
        keep={
          rejecting === true ? (
            <Trans>Keep the proposal</Trans>
          ) : (
            <Trans>Keep the key as it is</Trans>
          )
        }
        act={rejecting === true ? <Trans>Reject it</Trans> : <Trans>Add and publish</Trans>}
        variant="default"
        pending={decide.isPending}
        problem={problemOf(decide)}
        onAct={() => decide.mutate(rejecting === true)}
      />
    </li>
  );
}

/** What adding the proposed answer does. */
function ApproveText({ students }: { students: number }) {
  return (
    <>
      <Trans>
        The exam is published again with this answer, so tests from now on count it. Changes waiting
        in the exam’s draft are published with it.
      </Trans>{" "}
      <Plural
        value={students}
        one="The # student of this test who gave it gets the mark."
        other="The # students of this test who gave it get the mark."
      />
    </>
  );
}

/** What rejecting a proposal does. */
function RejectText() {
  return (
    <Trans>
      The key stays as it is and the students keep their marks. Claude will not propose this answer
      again.
    </Trans>
  );
}

/** Approves or rejects the proposal; on success says so and reads again what it changed. */
function useDecide(testId: number, proposal: KeyProposal, onDone: (done: ReactNode) => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (
      reject: boolean,
    ): Promise<approveKeyProposalResponse | rejectKeyProposalResponse> =>
      reject ? rejectKeyProposal(testId, proposal.id) : approveKeyProposal(testId, proposal.id),
    onSuccess: async (response) => {
      const answer = proposal.answer;
      if (response.status === 200) {
        const students = response.data.students;
        onDone(
          <>
            <Trans>“{answer}” is in the key and published.</Trans>{" "}
            <Plural value={students} one="Counted for # student." other="Counted for # students." />
          </>,
        );
      } else if (response.status === 204) {
        onDone(<Trans>“{answer}” rejected: the key stays as it is.</Trans>);
      } else {
        return;
      }
      // The key, the exam, the results and every work of the test changed:
      // what is on screen is read again, the rest when next shown.
      await queryClient.invalidateQueries();
    },
  });
}

/** What went wrong with the last try, in the dialog; `null` when nothing did. */
function problemOf(decide: ReturnType<typeof useDecide>): ReactNode {
  const response = decide.data;
  if (decide.isError) {
    return <Trans>Nothing changed. Reload the page.</Trans>;
  }
  switch (response?.status) {
    case undefined:
    case 200:
    case 204:
      return null;
    case 422:
      return <RefusalText refusal={response.data} />;
    default:
      return <Trans>Nothing changed. Reload the page.</Trans>;
  }
}

/** Why the proposal was not decided. */
function RefusalText({ refusal }: { refusal: ProposalRefusal }) {
  switch (refusal.code) {
    case "decided":
      return <Trans>This proposal was decided already. Reload the page.</Trans>;
    case "answering":
      return (
        <Trans>The students who gave this answer are answering again. Try once they hand in.</Trans>
      );
    case "nobody":
    case "not_applicable":
      return <Trans>No student’s answer is marked wrong for it now. Reject the proposal.</Trans>;
    case "not_in_draft":
      return (
        <Trans>
          This question is no longer in the exam’s draft. Add the answer there, then reject the
          proposal.
        </Trans>
      );
    case "draft_problems":
      return (
        <Trans>
          The exam’s draft has problems to fix before it is published. Fix them in the editor, then
          add the answer.
        </Trans>
      );
  }
}
