import { Trans, useLingui } from "@lingui/react/macro";
import { Plus } from "lucide-react";
import { type FormEvent, useState } from "react";
import { cn } from "cn";
import { Problem } from "@/components/states/Problem";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Button, buttonVariants } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  type Group,
  type GroupInput,
  type Level,
  type Student,
  useCreateGroup,
  useUpdateGroup,
} from "../api/generated/api.ts";
import { GROUP_LEVELS, isGroupLevel } from "./levels.ts";
import { useRefreshStudents } from "./refresh.ts";

/** The button that opens the form of a new group, and its dialog. */
export function NewGroupButton({ students }: { students: Student[] }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={cn(buttonVariants({ variant: "outline" }))}>
        <Plus aria-hidden />
        <Trans>New group</Trans>
      </DialogTrigger>
      <DialogContent showCloseButton={false} className="sm:max-w-lg">
        {open ? <GroupForm students={students} onDone={() => setOpen(false)} /> : null}
      </DialogContent>
    </Dialog>
  );
}

/** The form of an existing group, opened from its menu. */
export function EditGroupDialog({
  group,
  students,
  open,
  onOpenChange,
}: {
  group: Group;
  students: Student[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent showCloseButton={false} className="sm:max-w-lg">
        {open ? (
          <GroupForm group={group} students={students} onDone={() => onOpenChange(false)} />
        ) : null}
      </DialogContent>
    </Dialog>
  );
}

/** Creates the group (`id` is `null`) or saves it; the status of the answer. */
function useSaveGroup(onDone: () => void) {
  const refresh = useRefreshStudents();
  const onSuccess = async (response: { status: number }) => {
    if (response.status === 201 || response.status === 204) {
      await refresh();
      onDone();
    }
  };
  const create = useCreateGroup({ mutation: { onSuccess } });
  const update = useUpdateGroup({ mutation: { onSuccess } });
  return {
    save: (id: number | null, data: GroupInput) =>
      id === null ? create.mutate({ data }) : update.mutate({ id, data }),
    pending: create.isPending || update.isPending,
    failed: create.isError || update.isError,
    status: create.data?.status ?? update.data?.status,
    reset: () => (create.reset(), update.reset()),
  };
}

/** Name, level and students of a group, saved all at once. */
function GroupForm({
  group,
  students,
  onDone,
}: {
  group?: Group;
  students: Student[];
  onDone: () => void;
}) {
  const [name, setName] = useState(group?.name ?? "");
  const [level, setLevel] = useState<Level>(group?.level ?? "A2_KEY");
  const [chosen, setChosen] = useState(new Set(group?.student_ids ?? []));
  const saving = useSaveGroup(onDone);
  const toggle = (id: number) => {
    const next = new Set(chosen);
    if (!next.delete(id)) {
      next.add(id);
    }
    saving.reset();
    setChosen(next);
  };
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    saving.save(group?.id ?? null, { name, level, student_ids: [...chosen] });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <DialogHeader>
        <DialogTitle>
          {group ? <Trans>Edit the group</Trans> : <Trans>New group</Trans>}
        </DialogTitle>
      </DialogHeader>
      <TextField
        id="group-name"
        label={<Trans>Name</Trans>}
        value={name}
        onChange={(event) => (saving.reset(), setName(event.target.value))}
        required
      />
      <SelectField
        id="group-level"
        label={<Trans>Level</Trans>}
        items={GROUP_LEVELS}
        value={level}
        onPick={(picked) => isGroupLevel(picked) && (saving.reset(), setLevel(picked))}
      />
      <GroupMembers students={students} chosen={chosen} onToggle={toggle} />
      <SaveProblem failed={saving.failed} status={saving.status} />
      <DialogFooter>
        <DialogClose className={cn(buttonVariants({ variant: "outline" }))}>
          <Trans>Close</Trans>
        </DialogClose>
        <Button type="submit" disabled={name.trim() === "" || saving.pending}>
          <Trans>Save the group</Trans>
        </Button>
      </DialogFooter>
    </form>
  );
}

/** A checkbox per student; the ticked ones are in the group. */
function GroupMembers({
  students,
  chosen,
  onToggle,
}: {
  students: Student[];
  chosen: Set<number>;
  onToggle: (id: number) => void;
}) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Students</Trans>
      </legend>
      {students.length === 0 ? (
        <p className="text-muted-foreground">
          <Trans>No students yet. Create their accounts first.</Trans>
        </p>
      ) : (
        <div className="grid max-h-64 grid-cols-1 gap-2 overflow-y-auto py-2 sm:grid-cols-2">
          {students.map((student) => (
            <Label key={student.id} className="font-normal">
              <Checkbox
                checked={chosen.has(student.id)}
                onCheckedChange={() => onToggle(student.id)}
              />
              {student.username}
            </Label>
          ))}
        </div>
      )}
    </fieldset>
  );
}

/** Why the group was not saved, in the teacher's language. */
function SaveProblem({ failed, status }: { failed: boolean; status: number | undefined }) {
  const { t } = useLingui();
  if (failed) {
    return <Problem>{t`The server cannot be reached. Try again.`}</Problem>;
  }
  if (status === undefined || status === 201 || status === 204) {
    return null;
  }
  if (status === 409) {
    return <Problem>{t`Another group has this name. Choose another one.`}</Problem>;
  }
  return <Problem>{t`The group was not saved. Reload the page and try again.`}</Problem>;
}
