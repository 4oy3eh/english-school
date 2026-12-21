import { Trans } from "@lingui/react/macro";
import { useParams } from "@tanstack/react-router";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { useGetAttempt } from "../api/generated/api.ts";
import { Runner } from "../runner/Runner.tsx";
import { inPaperOrder } from "../runner/useAttempt.ts";
import { EndScreen, ResumeScreen } from "../runner/Screens.tsx";

/**
 * A student's test (`/tests/$attemptId`, whole screen): the runner while
 * its time runs, "Start" when the teacher gave more minutes after it
 * stopped, and how it ended once finished.
 */
export function TestRunPage() {
  const { attemptId } = useParams({ from: "/test/tests/$attemptId" });
  // Read again only when the runner asks (time up, handed in, "Start"):
  // a read on window focus would reset the clock in the middle of a hand-in.
  // The time stays in step through the answers to the saves.
  const attempt = useGetAttempt(Number(attemptId), {
    query: { refetchOnWindowFocus: false },
  });
  const { refetch } = attempt;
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
        />
      );
  }
}
