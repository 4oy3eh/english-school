import { Trans, useLingui } from "@lingui/react/macro";
import { EllipsisVertical, KeyRound, LockOpen, UserX } from "lucide-react";
import { useState } from "react";
import { cn } from "cn";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Badge } from "@/components/ui/badge";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { type Group, type Student, useFreeName, useLiftWait } from "../api/generated/api.ts";
import { PasswordDialog } from "./PasswordDialog.tsx";
import { useRefreshStudents } from "./refresh.ts";

/** The students with whether they may log in, their groups, and a menu each. */
export function StudentTable({ students, groups }: { students: Student[]; groups: Group[] }) {
  const { t } = useLingui();
  const groupNames = new Map(groups.map((group) => [group.id, group.name]));
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Username</Trans>
          </TableHead>
          <TableHead>
            <Trans>Groups</Trans>
          </TableHead>
          <TableHead aria-label={t`Actions`} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {students.map((student) => (
          <StudentRow
            key={student.id}
            student={student}
            groups={student.group_ids.flatMap((id) => groupNames.get(id) ?? [])}
          />
        ))}
      </TableBody>
    </Table>
  );
}

/**
 * One student: username (with the wait after wrong passwords under it, so a
 * phone needs no extra column), group names, then the menu.
 */
function StudentRow({ student, groups }: { student: Student; groups: string[] }) {
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        <span className="font-medium">{student.username}</span>
        {student.has_password ? null : (
          <Badge variant="outline" className="ml-2">
            <Trans>no password yet</Trans>
          </Badge>
        )}
        {student.locked ? <LoginWaits student={student} /> : null}
      </TableCell>
      <TableCell className="whitespace-normal">
        {groups.length === 0 ? (
          <span className="text-muted-foreground">
            <Trans>no group</Trans>
          </span>
        ) : (
          groups.join(", ")
        )}
      </TableCell>
      <TableCell className="text-right">
        <StudentActions student={student} />
      </TableCell>
    </TableRow>
  );
}

/**
 * After too many wrong passwords the student's logins wait a minute; the
 * teacher lets them in at once.
 */
function LoginWaits({ student }: { student: Student }) {
  const { t } = useLingui();
  const refresh = useRefreshStudents();
  const lift = useLiftWait({ mutation: { onSuccess: refresh } });
  const failed = lift.isError || (lift.data !== undefined && lift.data.status !== 204);
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2">
      <Badge variant="outline">
        <Trans>Waits after wrong passwords</Trans>
      </Badge>
      <Button
        type="button"
        variant="outline"
        size="sm"
        disabled={lift.isPending}
        onClick={() => lift.mutate({ id: student.id })}
      >
        <LockOpen aria-hidden />
        <Trans>Let in now</Trans>
      </Button>
      {failed ? (
        <span role="alert" className="text-sm text-destructive">
          {t`Not done. Try again.`}
        </span>
      ) : null}
    </div>
  );
}

/** The menu of one student: a new password, and freeing a taken name. */
function StudentActions({ student }: { student: Student }) {
  const { t } = useLingui();
  const [passwordOpen, setPasswordOpen] = useState(false);
  const [freeing, setFreeing] = useState(false);
  const username = student.username;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={t`Actions for ${username}`}
          className={cn(buttonVariants({ variant: "ghost", size: "icon" }))}
        >
          <EllipsisVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent className="min-w-48">
          <DropdownMenuItem onClick={() => setPasswordOpen(true)}>
            <KeyRound aria-hidden />
            <Trans>New password</Trans>
          </DropdownMenuItem>
          {student.has_password ? (
            <DropdownMenuItem variant="destructive" onClick={() => setFreeing(true)}>
              <UserX aria-hidden />
              <Trans>Free the name</Trans>
            </DropdownMenuItem>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>
      <PasswordDialog student={student} open={passwordOpen} onOpenChange={setPasswordOpen} />
      <FreeNameDialog student={student} open={freeing} onOpenChange={setFreeing} />
    </>
  );
}

/**
 * Asks before freeing a name taken by mistake: the password goes, whoever
 * is logged in under it is logged out, and the name may be picked again
 * from a test's list. The answers given under it stay.
 */
function FreeNameDialog({
  student,
  open,
  onOpenChange,
}: {
  student: Student;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const refresh = useRefreshStudents();
  const free = useFreeName({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          await refresh();
          onOpenChange(false);
        }
      },
    },
  });
  const failed = free.isError || (free.data !== undefined && free.data.status !== 204);
  const username = student.username;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => (free.reset(), onOpenChange(next))}
      title={<Trans>Free the name {username}?</Trans>}
      text={
        <Trans>
          Whoever is logged in under it is logged out, and the student picks the name again from the
          test's link with a new password. Answers given under the name stay.
        </Trans>
      }
      keep={<Trans>Keep it</Trans>}
      act={<Trans>Free the name</Trans>}
      pending={free.isPending}
      problem={failed ? <Trans>Not done. Try again.</Trans> : null}
      onAct={() => free.mutate({ id: student.id })}
    />
  );
}
