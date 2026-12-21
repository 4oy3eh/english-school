import { Trans, useLingui } from "@lingui/react/macro";
import { type FormEvent, useState } from "react";
import { cn } from "cn";
import { Problem } from "@/components/states/Problem";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { type Student, useSetPassword } from "../api/generated/api.ts";
import { PasswordField } from "./NewStudentDialog.tsx";
import { MIN_PASSWORD_LENGTH, useRefreshStudents } from "./refresh.ts";

/** Gives a student a new password; their open sessions end. */
export function PasswordDialog({
  student,
  open,
  onOpenChange,
}: {
  student: Student;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        {open ? <PasswordForm student={student} onDone={() => onOpenChange(false)} /> : null}
      </DialogContent>
    </Dialog>
  );
}

/** The new password and the button that sets it. */
function PasswordForm({ student, onDone }: { student: Student; onDone: () => void }) {
  const { t } = useLingui();
  const [password, setPassword] = useState("");
  const refresh = useRefreshStudents();
  const set = useSetPassword({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          await refresh();
          onDone();
        }
      },
    },
  });
  const status = set.data?.status;
  const failed = set.isError || (status !== undefined && status !== 204);
  const username = student.username;
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    set.mutate({ id: student.id, data: { password } });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <DialogHeader>
        <DialogTitle>
          <Trans>A new password for {username}</Trans>
        </DialogTitle>
        <DialogDescription>
          <Trans>The student is logged out everywhere and logs in with the new password.</Trans>
        </DialogDescription>
      </DialogHeader>
      <PasswordField value={password} onChange={(next) => (set.reset(), setPassword(next))} />
      {failed ? <Problem>{t`The password was not changed. Try again.`}</Problem> : null}
      <DialogFooter>
        <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
          <Trans>Keep the old password</Trans>
        </DialogClose>
        <Button type="submit" disabled={password.length < MIN_PASSWORD_LENGTH || set.isPending}>
          <Trans>Set the new password</Trans>
        </Button>
      </DialogFooter>
    </form>
  );
}
