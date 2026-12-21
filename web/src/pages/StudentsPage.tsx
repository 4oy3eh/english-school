import { Trans } from "@lingui/react/macro";
import { UserPlus, UsersRound } from "lucide-react";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";
import { type Group, type Student, useListGroups, useListStudents } from "../api/generated/api.ts";
import { GroupTable } from "../students/GroupTable.tsx";
import { NewGroupButton } from "../students/GroupDialog.tsx";
import { NewStudentButton } from "../students/NewStudentDialog.tsx";
import { StudentTable } from "../students/StudentTable.tsx";

/**
 * The teacher's "Students" section: the students' accounts (a new one, a
 * new password, letting in a student whose logins wait) and the groups.
 */
export function StudentsPage() {
  const students = useListStudents();
  const groups = useListGroups();
  if (students.isPending || groups.isPending) {
    return <Loading />;
  }
  if (students.isError || groups.isError) {
    return <Unreachable />;
  }
  const status: number = students.data.status;
  if (students.data.status !== 200 || groups.data.status !== 200) {
    return (
      <ServerProblem status={status === 200 ? groups.data.status : status} forRole="teacher" />
    );
  }
  return (
    <div className="flex flex-col gap-8">
      <h1 className="text-2xl font-semibold">
        <Trans>Students</Trans>
      </h1>
      <Accounts students={students.data.data} groups={groups.data.data} />
      <Groups groups={groups.data.data} students={students.data.data} />
    </div>
  );
}

/** The students' accounts and the button that creates one. */
function Accounts({ students, groups }: { students: Student[]; groups: Group[] }) {
  return (
    <section aria-labelledby="accounts-heading" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h2 id="accounts-heading" className="text-xl font-semibold">
          <Trans>Accounts</Trans>
        </h2>
        <NewStudentButton />
      </div>
      {students.length === 0 ? (
        <EmptyState
          icon={UserPlus}
          title={<Trans>No students yet.</Trans>}
          next={
            <Trans>Create an account with “New student” and give the student its password.</Trans>
          }
        />
      ) : (
        <StudentTable students={students} groups={groups} />
      )}
    </section>
  );
}

/** The groups and the button that creates one. */
function Groups({ groups, students }: { groups: Group[]; students: Student[] }) {
  return (
    <section aria-labelledby="groups-heading" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h2 id="groups-heading" className="text-xl font-semibold">
          <Trans>Groups</Trans>
        </h2>
        <NewGroupButton students={students} />
      </div>
      {groups.length === 0 ? (
        <EmptyState
          icon={UsersRound}
          title={<Trans>No groups yet.</Trans>}
          next={<Trans>Make one with “New group”: a name, a level and its students.</Trans>}
        />
      ) : (
        <GroupTable groups={groups} students={students} />
      )}
    </section>
  );
}
