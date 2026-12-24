import { Trans } from "@lingui/react/macro";
import { type ReactNode, useEffect } from "react";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { useGetAttempt } from "../api/generated/api.ts";
import { Runner } from "./Runner.tsx";
import { EndScreen, ResumeScreen } from "./Screens.tsx";
import { inPaperOrder } from "./useAttempt.ts";

/**
 * A student's attempt: the runner while its time runs, "Start" when the
 * teacher gave more minutes after it stopped, and how it ended once
 * finished. In a mock exam lesson (step 5.1f) `lead` is the part the
 * teacher shows when they lead the parts, `notice` says which recording
 * plays from the teacher's speaker, and `stopped` turns true when the
 * teacher stops the test: the attempt is read again at once, so it ends.
 */
export function AttemptScreen({
  attemptId,
  lead = null,
  notice = null,
  stopped = false,
}: {
  attemptId: number;
  lead?: number | null;
  notice?: ReactNode;
  stopped?: boolean;
}) {
  // Read again only when the runner asks (time up, handed in, "Start"):
  // a read on window focus would reset the clock in the middle of a hand-in.
  // The time stays in step through the answers to the saves.
  const attempt = useGetAttempt(attemptId, { query: { refetchOnWindowFocus: false } });
  const { refetch } = attempt;
  useEffect(() => {
    if (stopped) {
      void refetch();
    }
  }, [stopped, refetch]);
  if (attempt.isPending) {
    return <Loading />;
  }
  if (attempt.isError) {
    return <Unreachable />;
  }
  const status: number = attempt.data.status;
  if (status === 404) {
    return (
      <Problem>
        <Trans>There is no such test of yours. Open it from My tests.</Trans>
      </Problem>
    );
  }
  if (attempt.data.status !== 200) {
    return <ServerProblem status={status} forRole="student" />;
  }
  const data = attempt.data.data;
  const { time } = data;
  switch (time.state) {
    case "finished":
      return <EndScreen title={data.title} ending={time.ending} />;
    case "waiting":
      return (
        <ResumeScreen
          attemptId={data.id}
          title={data.title}
          minutes={time.minutes}
          onResumed={refetch}
        />
      );
    case "running":
      return (
        <Runner
          key={data.id}
          attempt={{ ...data, sections: inPaperOrder(data.sections) }}
          server={{ remainingMs: time.remaining_ms, syncedAt: attempt.dataUpdatedAt }}
          onEnded={refetch}
          lead={lead}
          notice={notice}
        />
      );
  }
}
