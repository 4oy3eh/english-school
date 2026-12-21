import { Trans, useLingui } from "@lingui/react/macro";
import { EllipsisVertical, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { cn } from "cn";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { buttonVariants } from "@/components/ui/button";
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
import { type Group, type Student, useDeleteGroup } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { EditGroupDialog } from "./GroupDialog.tsx";
import { useRefreshStudents } from "./refresh.ts";

/** The groups with their level and students, and a menu each. */
export function GroupTable({ groups, students }: { groups: Group[]; students: Student[] }) {
  const { t } = useLingui();
  const usernames = new Map(students.map((student) => [student.id, student.username]));
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Group</Trans>
          </TableHead>
          <TableHead>
            <Trans>Level</Trans>
          </TableHead>
          <TableHead>
            <Trans>Students</Trans>
          </TableHead>
          <TableHead aria-label={t`Actions`} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {groups.map((group) => (
          <TableRow key={group.id}>
            <TableCell className="font-medium whitespace-normal">{group.name}</TableCell>
            <TableCell>{LEVEL_NAMES[group.level]}</TableCell>
            <TableCell className="whitespace-normal">
              <Members names={group.student_ids.flatMap((id) => usernames.get(id) ?? [])} />
            </TableCell>
            <TableCell className="text-right">
              <GroupActions group={group} students={students} />
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** The usernames of a group's students, or that it has none. */
function Members({ names }: { names: string[] }) {
  if (names.length === 0) {
    return (
      <span className="text-muted-foreground">
        <Trans>no students</Trans>
      </span>
    );
  }
  return <>{names.join(", ")}</>;
}

/** The dialogs the menu of a group opens. */
const EDIT = "edit";
const DELETE = "delete";
type DialogName = typeof EDIT | typeof DELETE;

/** The menu of one group: edit it, delete it (asks first). */
function GroupActions({ group, students }: { group: Group; students: Student[] }) {
  const { t } = useLingui();
  const [dialog, setDialog] = useState<DialogName | null>(null);
  const name = group.name;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          aria-label={t`Actions for ${name}`}
          className={cn(buttonVariants({ variant: "ghost", size: "icon" }))}
        >
          <EllipsisVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent className="min-w-48">
          <DropdownMenuItem onClick={() => setDialog(EDIT)}>
            <Pencil aria-hidden />
            <Trans>Edit</Trans>
          </DropdownMenuItem>
          <DropdownMenuItem variant="destructive" onClick={() => setDialog(DELETE)}>
            <Trash2 aria-hidden />
            <Trans>Delete</Trans>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <EditGroupDialog
        group={group}
        students={students}
        open={dialog === EDIT}
        onOpenChange={(open) => setDialog(open ? EDIT : null)}
      />
      <DeleteGroupDialog
        group={group}
        open={dialog === DELETE}
        onOpenChange={(open) => setDialog(open ? DELETE : null)}
      />
    </>
  );
}

/** Asks before deleting a group; its students keep their accounts. */
function DeleteGroupDialog({
  group,
  open,
  onOpenChange,
}: {
  group: Group;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const refresh = useRefreshStudents();
  const remove = useDeleteGroup({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          onOpenChange(false);
          await refresh();
        }
      },
    },
  });
  const failed = remove.isError || (remove.data !== undefined && remove.data.status !== 204);
  const name = group.name;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => (remove.reset(), onOpenChange(next))}
      title={<Trans>Delete the group {name}?</Trans>}
      text={<Trans>Its students keep their accounts.</Trans>}
      keep={<Trans>Keep the group</Trans>}
      act={<Trans>Delete the group</Trans>}
      pending={remove.isPending}
      problem={failed ? <Trans>The group was not deleted. Reload the page.</Trans> : null}
      onAct={() => remove.mutate({ id: group.id })}
    />
  );
}
