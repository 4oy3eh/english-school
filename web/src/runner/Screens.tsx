import { Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { CircleCheck, Play, TimerOff } from "lucide-react";
import type { ReactNode } from "react";
import { Problem } from "@/components/states/Problem";
import { Button, buttonVariants } from "@/components/ui/button";
import { type Ending, useResumeAttempt } from "../api/generated/api.ts";
import { minutesText } from "../exam/papers.ts";

/** The frame of a test that is not running: its title, a message, what to do. */
function Screen({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="mx-auto flex max-w-2xl flex-col gap-4 px-4 py-6">
      <h1 className="text-2xl font-semibold">{title}</h1>
      {children}
    </main>
  );
}

/** A link back to "My tests". */
function BackToTests() {
  return (
    <Link to="/tests" className={cn(buttonVariants({ variant: "outline" }), "self-start")}>
      <Trans>Back to My tests</Trans>
    </Link>
  );
}

/** A finished attempt: handed in, or its time ran out; the answers are kept. */
export function EndScreen({ title, ending }: { title: string; ending: Ending }) {
  return (
    <Screen title={title}>
      <p className="flex items-center gap-2 font-medium">
        {ending === "submitted" ? (
          <>
            <CircleCheck aria-hidden className="size-5 text-success" />
            <Trans>You handed in the test. Your answers are saved.</Trans>
          </>
        ) : (
          <>
            <TimerOff aria-hidden className="size-5" />
            <Trans>The time is up. Your answers are saved.</Trans>
          </>
        )}
      </p>
      <BackToTests />
    </Screen>
  );
}

/**
 * An attempt whose time stopped and that got more minutes: "Start" runs
 * them from now, the answers kept and the test where it stopped.
 */
export function ResumeScreen({
  attemptId,
  title,
  minutes,
  onResumed,
}: {
  attemptId: number;
  title: string;
  minutes: number;
  onResumed: () => Promise<unknown>;
}) {
  const { i18n } = useLingui();
  const resume = useResumeAttempt({
    mutation: {
      // `409`: nothing waits any more; the attempt read again shows why.
      onSuccess: async (response) => {
        const status: number = response.status;
        if (status === 200 || status === 409) {
          await onResumed();
        }
      },
    },
  });
  const time = minutesText(minutes, i18n.locale);
  const status: number | undefined = resume.data?.status;
  return (
    <Screen title={title}>
      <p>
        <Trans>Your teacher gave you more time: {time}. Your answers are kept.</Trans>
      </p>
      {resume.isError || (status !== undefined && status !== 200 && status !== 409) ? (
        <Problem>
          <Trans>The server cannot be reached. Try again.</Trans>
        </Problem>
      ) : null}
      <div className="flex flex-wrap gap-2">
        <Button disabled={resume.isPending} onClick={() => resume.mutate({ id: attemptId })}>
          <Play aria-hidden />
          <Trans>Start ({time})</Trans>
        </Button>
        <BackToTests />
      </div>
    </Screen>
  );
}
