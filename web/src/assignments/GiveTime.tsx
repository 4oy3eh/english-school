import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { cn } from "cn";
import { TimerReset } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { TextField } from "@/components/TextField";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { type AttemptTime, getListAssignmentsQueryKey, useGiveTime } from "../api/generated/api.ts";
import { minutesText } from "../exam/papers.ts";
import { MAX_MINUTES, validMinutes } from "./draft.ts";

/**
 * Where a student's attempt stood when the page was read: not started,
 * answering with the time left, waiting to start minutes given after it
 * stopped, handed in, or out of time.
 */
export function AttemptState({ attempt }: { attempt: AttemptTime | undefined }) {
  const { i18n } = useLingui();
  if (attempt === undefined) {
    return <Trans>not started</Trans>;
  }
  switch (attempt.state) {
    case "running": {
      const left = minutesText(Math.ceil(attempt.remaining_ms / 60_000), i18n.locale);
      return <Trans>answering, {left} left</Trans>;
    }
    case "waiting": {
      const given = minutesText(attempt.minutes, i18n.locale);
      return <Trans>{given} given, not started yet</Trans>;
    }
    case "finished":
      return attempt.ending === "submitted" ? <Trans>handed in</Trans> : <Trans>time is up</Trans>;
  }
}

/**
 * "Give time" on a started student's row: minutes added to the attempt.
 * While it runs its end moves; after it stopped the student starts them
 * from "My tests". A form in a dialog: closing it loses nothing.
 */
export function GiveTimeButton({
  testId,
  studentId,
  username,
}: {
  testId: number;
  studentId: number;
  username: string;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={cn(buttonVariants({ variant: "outline" }))}>
        <TimerReset aria-hidden />
        <Trans>Give time</Trans>
      </DialogTrigger>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        {open ? (
          <GiveTimeForm
            testId={testId}
            studentId={studentId}
            username={username}
            onDone={() => setOpen(false)}
          />
        ) : null}
      </DialogContent>
    </Dialog>
  );
}

/** The minutes to give and "Give the minutes"; the server's refusal shows inside. */
function GiveTimeForm({
  testId,
  studentId,
  username,
  onDone,
}: {
  testId: number;
  studentId: number;
  username: string;
  onDone: () => void;
}) {
  const queryClient = useQueryClient();
  const [minutes, setMinutes] = useState("10");
  const give = useGiveTime({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200) {
          await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
          onDone();
        }
      },
    },
  });
  const valid = validMinutes(minutes, 1);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    // The dialog sits in the test's form in React's tree: its submit stays here.
    event.stopPropagation();
    if (valid) {
      give.mutate({ id: testId, studentId, data: { minutes: Number(minutes) } });
    }
  };
  const status: number | undefined = give.data?.status;
  return (
    <form onSubmit={submit} className="flex flex-col gap-4" noValidate>
      <DialogHeader>
        <DialogTitle>
          <Trans>Give {username} more time</Trans>
        </DialogTitle>
        <DialogDescription>
          <Trans>
            If the test is running, it ends later. If the time is over, the student starts the
            minutes from My tests, with the answers kept.
          </Trans>
        </DialogDescription>
      </DialogHeader>
      <TextField
        id="give-minutes"
        label={<Trans>Minutes (1–{MAX_MINUTES})</Trans>}
        type="number"
        inputMode="numeric"
        min={1}
        max={MAX_MINUTES}
        className="w-32"
        aria-invalid={!valid}
        value={minutes}
        onChange={(event) => (give.reset(), setMinutes(event.target.value))}
      />
      {give.isError || (status !== undefined && status !== 200) ? (
        <Problem>
          {give.isError ? (
            <Trans>The server cannot be reached. Try again.</Trans>
          ) : (
            <Trans>The time was not given. Reload the page and try again.</Trans>
          )}
        </Problem>
      ) : null}
      <DialogFooter>
        <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
          <Trans>Close</Trans>
        </DialogClose>
        <Button type="submit" disabled={!valid || give.isPending}>
          <Trans>Give the minutes</Trans>
        </Button>
      </DialogFooter>
    </form>
  );
}
