import { Trans, useLingui } from "@lingui/react/macro";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Lightbulb } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type Draft,
  type Explanations,
  askDrafts,
  getListExplanationsQueryKey,
  useListExplanations,
} from "../api/generated/api.ts";
import { DraftItem } from "../explanations/DraftItem.tsx";
import { ExplanationStats } from "../explanations/ExplanationStats.tsx";

/** Drafts asked for with one click. */
const BATCH = 10;

/** How often the page asks again while the AI writes, in milliseconds. */
const REFRESH_MS = 10_000;

/** Whether the AI still writes one of `drafts`. */
function writing(drafts: Draft[]): boolean {
  return drafts.some((draft) => draft.ai === "queued" || draft.ai === "working");
}

/**
 * The teacher's "Explanations" section (step 4.3): drafts by the AI on
 * random questions, checked one by one ("Satisfied: approve it" or "Not
 * satisfied" with why and a correction), and what the marks so far show.
 * Only an approved text appears, in the exam's preview; students see none.
 */
export function ExplanationsPage() {
  const explanations = useListExplanations({
    query: {
      refetchInterval: (query) => {
        const answer = query.state.data;
        return answer?.status === 200 && writing(answer.data.drafts) ? REFRESH_MS : false;
      },
    },
  });
  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-semibold">
          <Trans>Explanations</Trans>
        </h1>
        <p className="text-muted-foreground">
          <Trans>
            The AI explains why the key of a question is right. Check each draft: only an approved
            text is shown, in the exam’s preview. Students do not see explanations yet.
          </Trans>
        </p>
      </div>
      {explanations.isPending ? (
        <Loading />
      ) : explanations.isError ? (
        <Unreachable />
      ) : explanations.data.status === 200 ? (
        <Loaded explanations={explanations.data.data} />
      ) : (
        <ServerProblem status={explanations.data.status} forRole="teacher" />
      )}
    </div>
  );
}

/** The statistics, "Ask for drafts" and the drafts once they are read. */
function Loaded({ explanations }: { explanations: Explanations }) {
  // Drafts marked on this page stay in view, so a mark can be changed;
  // the server lists only the unmarked ones.
  const [marked, setMarked] = useState<ReadonlyMap<number, Draft>>(new Map());
  const queryClient = useQueryClient();
  const onMarked = (draft: Draft) => {
    setMarked(new Map(marked).set(draft.job_id, draft));
    void queryClient.invalidateQueries({ queryKey: getListExplanationsQueryKey() });
  };
  const waiting = explanations.drafts.filter((draft) => !marked.has(draft.job_id));
  const drafts = [...waiting, ...marked.values()].sort(
    (first, second) => first.job_id - second.job_id,
  );
  return (
    <>
      <section aria-labelledby="stats-heading" className="flex flex-col gap-3">
        <h2 id="stats-heading" className="text-xl font-semibold">
          <Trans>What the marks show</Trans>
        </h2>
        <ExplanationStats stats={explanations.stats} />
      </section>
      <section aria-labelledby="drafts-heading" className="flex flex-col gap-4">
        <h2 id="drafts-heading" className="text-xl font-semibold">
          <Trans>Drafts to check</Trans>
        </h2>
        <AskDrafts />
        {drafts.length === 0 ? (
          <EmptyState
            icon={Lightbulb}
            title={<Trans>No drafts to check</Trans>}
            next={<Trans>Ask the AI for drafts on {BATCH} random questions.</Trans>}
          />
        ) : (
          <ol className="flex flex-col divide-y">
            {drafts.map((draft) => (
              <li key={draft.job_id} className="py-6 first:pt-0">
                <DraftItem draft={marked.get(draft.job_id) ?? draft} onMarked={onMarked} />
              </li>
            ))}
          </ol>
        )}
      </section>
    </>
  );
}

/** "Ask for drafts on 10 random questions", what it asks of, and its outcome. */
function AskDrafts() {
  const { t } = useLingui();
  const queryClient = useQueryClient();
  const ask = useMutation({
    mutationFn: () => askDrafts({ count: BATCH }),
    onSuccess: (response) => {
      if (response.status === 200) {
        queryClient.setQueryData(getListExplanationsQueryKey(), response);
      }
    },
  });
  const status = ask.data?.status;
  return (
    <div className="flex flex-col items-start gap-2">
      <p className="text-muted-foreground">
        <Trans>
          Questions are picked at random from Reading and Use of English of published exams, without
          pictures; each draft asks for a short or a full text at random, so the counts can compare
          the two.
        </Trans>
      </p>
      <Button type="button" onClick={() => (ask.isPending ? undefined : ask.mutate())}>
        <Trans>Ask for drafts on {BATCH} random questions</Trans>
      </Button>
      <p aria-live="polite">
        {status === 422
          ? t`Every such question already has a draft. Publish more exams to get new ones.`
          : null}
      </p>
      {ask.isError || (status !== undefined && status !== 200 && status !== 422) ? (
        <Problem>{t`The drafts were not asked for. Reload the page.`}</Problem>
      ) : null}
    </div>
  );
}
