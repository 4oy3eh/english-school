import { Trans, useLingui } from "@lingui/react/macro";
import { ListChecks } from "lucide-react";
import { useState } from "react";
import { SelectField } from "@/components/SelectField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import type { Group, Student } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { GROUP_LEVELS } from "../students/levels.ts";

/** The filters' value for "no filter". */
const ALL = "all";

/** The students already chosen: a test's (with their extra minutes) or a lesson's. */
type Chosen = ReadonlyMap<number, string> | ReadonlySet<number>;

/**
 * The students the filters leave: every student without a filter, else the
 * students of the groups at the level, or of the one group.
 */
function shownStudents(students: Student[], groups: Group[], level: string, groupId: string) {
  if (level === ALL && groupId === ALL) {
    return students;
  }
  const inScope = groups.filter(
    (group) =>
      (level === ALL || group.level === level) && (groupId === ALL || String(group.id) === groupId),
  );
  const ids = new Set(inScope.flatMap((group) => group.student_ids));
  return students.filter((student) => ids.has(student.id));
}

/** The filters' choices: the levels the groups have, and the groups at the chosen level. */
function useFilterItems(groups: Group[], level: string) {
  const { t } = useLingui();
  const levels: Record<string, string> = { [ALL]: t`All levels` };
  for (const [key, name] of Object.entries(GROUP_LEVELS)) {
    if (groups.some((group) => group.level === key)) {
      levels[key] = name;
    }
  }
  const groupItems: Record<string, string> = { [ALL]: t`All groups` };
  for (const group of groups) {
    if (level === ALL || group.level === level) {
      groupItems[String(group.id)] = `${group.name} · ${LEVEL_NAMES[group.level]}`;
    }
  }
  return { levels, groupItems };
}

/**
 * The students of a test or a lesson, found by level, then group: a
 * checkbox per student the filters leave, and "Choose all shown". A
 * student who started a test stays chosen.
 */
export function StudentPicker({
  students,
  groups,
  chosen,
  started,
  onChoose,
}: {
  students: Student[];
  groups: Group[];
  chosen: Chosen;
  started: ReadonlySet<number>;
  onChoose: (ids: number[], chosen: boolean) => void;
}) {
  const [level, setLevel] = useState(ALL);
  const [groupId, setGroupId] = useState(ALL);
  const { levels, groupItems } = useFilterItems(groups, level);
  const shown = shownStudents(students, groups, level, groupId);
  return (
    <fieldset className="flex flex-col gap-4">
      <legend className="mb-2 font-medium">
        <Trans>Choose the students</Trans>
      </legend>
      <div className="flex flex-wrap items-end gap-4">
        <SelectField
          id="filter-level"
          label={<Trans>Level</Trans>}
          items={levels}
          value={level}
          onPick={(picked) => (setLevel(picked), setGroupId(ALL))}
        />
        <SelectField
          id="filter-group"
          label={<Trans>Group</Trans>}
          items={groupItems}
          value={groupId}
          onPick={setGroupId}
        />
        <Button
          type="button"
          variant="outline"
          disabled={shown.every((student) => chosen.has(student.id))}
          onClick={() =>
            onChoose(
              shown.map((student) => student.id),
              true,
            )
          }
        >
          <ListChecks aria-hidden />
          <Trans>Choose all shown</Trans>
        </Button>
      </div>
      <StudentChecks shown={shown} chosen={chosen} started={started} onChoose={onChoose} />
    </fieldset>
  );
}

/** A checkbox per shown student, or why there is none. */
function StudentChecks({
  shown,
  chosen,
  started,
  onChoose,
}: {
  shown: Student[];
  chosen: Chosen;
  started: ReadonlySet<number>;
  onChoose: (ids: number[], chosen: boolean) => void;
}) {
  if (shown.length === 0) {
    return (
      <p className="text-muted-foreground">
        <Trans>No students here. Create their accounts or groups in Students.</Trans>
      </p>
    );
  }
  return (
    <div className="grid max-h-72 grid-cols-1 gap-2 overflow-y-auto py-2 sm:grid-cols-2 lg:grid-cols-3">
      {shown.map((student) => (
        <Label key={student.id} className="font-normal has-data-disabled:opacity-50">
          <Checkbox
            checked={chosen.has(student.id)}
            disabled={started.has(student.id)}
            onCheckedChange={(checked) => onChoose([student.id], checked)}
          />
          {student.username}
        </Label>
      ))}
    </div>
  );
}
