import { useParams } from "@tanstack/react-router";
import { AttemptScreen } from "../runner/AttemptScreen.tsx";

/**
 * A student's test (`/tests/$attemptId`, whole screen): the runner while
 * its time runs, "Start" when the teacher gave more minutes after it
 * stopped, and how it ended once finished.
 */
export function TestRunPage() {
  const { attemptId } = useParams({ from: "/test/tests/$attemptId" });
  return <AttemptScreen attemptId={Number(attemptId)} />;
}
