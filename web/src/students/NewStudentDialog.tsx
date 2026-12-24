import { Trans, useLingui } from "@lingui/react/macro";
import { UserPlus } from "lucide-react";
import { type FormEvent, useState } from "react";
import { cn } from "cn";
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
import { useCreateStudent } from "../api/generated/api.ts";
import { MIN_PASSWORD_LENGTH, useRefreshStudents } from "./refresh.ts";

/** The button that opens the new account form, and its dialog. */
export function NewStudentButton() {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonVariants()}>
        <UserPlus aria-hidden />
        <Trans>New student</Trans>
      </DialogTrigger>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        {open ? <NewStudentForm onDone={() => setOpen(false)} /> : null}
      </DialogContent>
    </Dialog>
  );
}

/** Why the server refused the account, in the teacher's language. */
function useRefusal(status: number | undefined, failed: boolean): string | null {
  const { t } = useLingui();
  if (failed) {
    return t`The server cannot be reached. Try again.`;
  }
  if (status === undefined || status === 201) {
    return null;
  }
  if (status === 409) {
    return t`Another account has this username. Choose another one.`;
  }
  return t`The account was not created. Try again.`;
}

/**
 * Username and password of a new student; the teacher gives both to the
 * student, or leaves the password out and the student makes it up on a
 * test's list of names (step 5.1i).
 */
function NewStudentForm({ onDone }: { onDone: () => void }) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const refresh = useRefreshStudents();
  const create = useCreateStudent({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 201) {
          await refresh();
          onDone();
        }
      },
    },
  });
  const refusal = useRefusal(create.data?.status, create.isError);
  const ready =
    username.trim() !== "" && (password === "" || password.length >= MIN_PASSWORD_LENGTH);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    create.mutate({ data: password === "" ? { username } : { username, password } });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <DialogHeader>
        <DialogTitle>
          <Trans>New student</Trans>
        </DialogTitle>
        <DialogDescription>
          <Trans>
            Give the student the username and the password. Without a password, the student makes it
            up when picking their name from the test's link.
          </Trans>
        </DialogDescription>
      </DialogHeader>
      <TextField
        id="new-student-username"
        label={<Trans>Username</Trans>}
        value={username}
        onChange={(event) => (create.reset(), setUsername(event.target.value))}
        autoComplete="off"
        required
      />
      <PasswordField
        value={password}
        onChange={(next) => (create.reset(), setPassword(next))}
        optional
      />
      {refusal === null ? null : <Problem>{refusal}</Problem>}
      <DialogFooter>
        <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
          <Trans>Close</Trans>
        </DialogClose>
        <Button type="submit" disabled={!ready || create.isPending}>
          <Trans>Create the account</Trans>
        </Button>
      </DialogFooter>
    </form>
  );
}

/**
 * A new password in plain view: the teacher reads it out or writes it down
 * for the student.
 */
export function PasswordField({
  value,
  onChange,
  optional = false,
}: {
  value: string;
  onChange: (value: string) => void;
  optional?: boolean;
}) {
  return (
    <div className="flex flex-col gap-1">
      <TextField
        id="student-password"
        label={<Trans>Password</Trans>}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        autoComplete="new-password"
        aria-describedby="student-password-hint"
        required={!optional}
      />
      <p id="student-password-hint" className="text-sm text-muted-foreground">
        {optional ? (
          <Trans>
            At least 8 characters, or empty: the student makes it up on the test's link. It is shown
            so you can give it to the student.
          </Trans>
        ) : (
          <Trans>At least 8 characters. It is shown so you can give it to the student.</Trans>
        )}
      </p>
    </div>
  );
}
