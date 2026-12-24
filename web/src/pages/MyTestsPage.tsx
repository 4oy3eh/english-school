import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ArrowRight, CircleCheck, ClipboardList, Play } from "lucide-react";
import { useState } from "react";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import {
  type MyAssignment,
  type myAssignmentsResponse,
  TestKind,
  getMyAssignmentsQueryKey,
  useJoinAssignment,
  useMyAssignments,
} from "../api/generated/api.ts";
import { momentText, scheduleText } from "../assignments/times.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { PAPER_NAMES, minutesText } from "../exam/papers.ts";

/** How often the list is read again, so a test that opens shows "Start". */
const REFRESH_MS = 30_000;

/** How often while an on-site test waits for its start: the class starts together. */
const START_REFRESH_MS = 5000;

/** Whether an on-site test of the list waits for its start. */
function waitsForStart(response: myAssignmentsResponse | undefined): boolean {
  return (
    response?.status === 200 &&
    response.data.some((test) => test.kind === TestKind.on_site && test.standing === "upcoming")
  );
}

/** The student's "My tests": the tests given to them that have not closed. */
export function MyTestsPage() {
  const tests = useMyAssignments({
    query: {
      refetchInterval: (query) => (waitsForStart(query.state.data) ? START_REFRESH_MS : REFRESH_MS),
    },
  });
  if (tests.isPending) {
    return <Loading />;
  }
  if (tests.isError) {
    return <Unreachable />;
  }
  const status: number = tests.data.status;
  if (tests.data.status !== 200) {
    return <ServerProblem status={status} forRole="student" />;
  }
  return (
    <div className="flex max-w-2xl flex-col gap-4">
      <h1 className="text-2xl font-semibold">
        <Trans>My tests</Trans>
      </h1>
      {tests.data.data.length === 0 ? (
        <EmptyState
          icon={ClipboardList}
          title={<Trans>No tests for you now.</Trans>}
          next={<Trans>When your teacher gives you a test, it appears here.</Trans>}
        />
      ) : (
        <ul className="flex flex-col divide-y rounded-lg border">
          {tests.data.data.map((test) => (
            <TestItem key={test.id} test={test} />
          ))}
        </ul>
      )}
    </div>
  );
}

/** One test: its title, level and papers, when it is open, its time, and what to do. */
function TestItem({ test }: { test: MyAssignment }) {
  const papers = test.papers.map((paper) => PAPER_NAMES[paper]).join(", ");
  return (
    <li className="flex flex-col gap-2 p-4">
      <h2 className="font-semibold">{test.title}</h2>
      <p className="text-muted-foreground">
        {LEVEL_NAMES[test.level]} · {papers}
      </p>
      <p>
        <WhenText test={test} />
      </p>
      <TestStep test={test} />
    </li>
  );
}

/**
 * When the test is sat and its time: in a window when it is open, on site
 * when everyone starts, or that the teacher starts it.
 */
function WhenText({ test }: { test: MyAssignment }) {
  const { i18n } = useLingui();
  const time = minutesText(test.minutes, i18n.locale);
  const when = scheduleText(test, i18n.locale);
  if (test.kind === TestKind.window) {
    return (
      <Trans>
        When: {when}. Time: {time}.
      </Trans>
    );
  }
  if (when === null) {
    return <Trans>Everyone starts together when the teacher starts the test. Time: {time}.</Trans>;
  }
  return (
    <Trans>
      Everyone starts together at {when}. Time: {time}.
    </Trans>
  );
}

/**
 * What the student can do now: wait for a test, start an open one, go on
 * with a started one (also one whose time stopped and that got more
 * minutes: the test asks to start them), or see it finished.
 */
function TestStep({ test }: { test: MyAssignment }) {
  switch (test.standing) {
    case "upcoming":
      return (
        <p className="text-muted-foreground">
          {test.kind === TestKind.on_site ? (
            <Trans>It has not started yet.</Trans>
          ) : (
            <Trans>It is not open yet.</Trans>
          )}
        </p>
      );
    case "open":
      return <StartButton test={test} />;
    case "running":
    case "waiting":
      return <ContinueButton test={test} />;
    case "finished":
      return (
        <p className="flex items-center gap-2 font-medium">
          <CircleCheck aria-hidden className="size-5 text-success" />
          <Trans>You have finished this test.</Trans>
        </p>
      );
  }
}

/** "Continue": the test's page, found through joining again (it gives the same attempt). */
function ContinueButton({ test }: { test: MyAssignment }) {
  const navigate = useNavigate();
  const join = useJoinAssignment({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200 || response.status === 201) {
          const attemptId = String(response.data.attempt_id);
          await navigate({ to: "/tests/$attemptId", params: { attemptId } });
        }
      },
    },
  });
  return (
    <div className="flex flex-col gap-2">
      <JoinProblem failed={join.isError} status={join.data?.status} />
      <Button
        className="self-start"
        disabled={join.isPending}
        onClick={() => join.mutate({ id: test.id })}
      >
        <Trans>Continue the test</Trans>
        <ArrowRight aria-hidden />
      </Button>
    </div>
  );
}

/** "Start" and the question before it: the time starts once the test does. */
function StartButton({ test }: { test: MyAssignment }) {
  const { i18n } = useLingui();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [asking, setAsking] = useState(false);
  const join = useJoinAssignment({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200 || response.status === 201) {
          setAsking(false);
          await queryClient.invalidateQueries({ queryKey: getMyAssignmentsQueryKey() });
          const attemptId = String(response.data.attempt_id);
          await navigate({ to: "/tests/$attemptId", params: { attemptId } });
        }
      },
    },
  });
  const title = test.title;
  return (
    <AlertDialog open={asking} onOpenChange={(open) => (join.reset(), setAsking(open))}>
      <Button className="self-start" onClick={() => setAsking(true)}>
        <Play aria-hidden />
        <Trans>Start</Trans>
      </Button>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>Start {title}?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <StartText test={test} locale={i18n.locale} />
          </AlertDialogDescription>
        </AlertDialogHeader>
        <JoinProblem failed={join.isError} status={join.data?.status} />
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Not yet</Trans>
          </AlertDialogCancel>
          <AlertDialogAction disabled={join.isPending} onClick={() => join.mutate({ id: test.id })}>
            <Trans>Start the test</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/**
 * What starting means: in a window the student's own time starts now; on
 * site it runs from everyone's start, so it says when it ends.
 */
function StartText({ test, locale }: { test: MyAssignment; locale: string }) {
  if (test.kind === TestKind.on_site && test.starts_at != null) {
    const ends = new Date(new Date(test.starts_at).getTime() + test.minutes * 60_000);
    const end = momentText(ends, locale);
    return <Trans>The test started for everyone. Your time ends at {end}.</Trans>;
  }
  const time = minutesText(test.minutes, locale);
  return <Trans>Your time starts now: {time}.</Trans>;
}

/** Why the test did not start, in the student's language. */
function JoinProblem({ failed, status }: { failed: boolean; status: number | undefined }) {
  if (failed) {
    return (
      <Problem>
        <Trans>The server cannot be reached. Try again.</Trans>
      </Problem>
    );
  }
  if (status === undefined || status === 200 || status === 201) {
    return null;
  }
  return (
    <Problem>
      <Trans>This test is not open now. Ask your teacher.</Trans>
    </Problem>
  );
}
