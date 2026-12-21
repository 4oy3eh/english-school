import { Trans } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { ClipboardList, Plus } from "lucide-react";
import { cn } from "cn";
import { EmptyState } from "@/components/states/EmptyState";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";
import { buttonVariants } from "@/components/ui/button";
import { useListAssignments } from "../api/generated/api.ts";
import { TestTable } from "../assignments/TestTable.tsx";

/**
 * The teacher's "Tests" section: an exam from the bank given to chosen
 * students in a window of time, one row per test, the latest to open first.
 */
export function TestsPage() {
  const tests = useListAssignments();
  if (tests.isPending) {
    return <Loading />;
  }
  if (tests.isError) {
    return <Unreachable />;
  }
  const status: number = tests.data.status;
  if (tests.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-semibold">
          <Trans>Tests</Trans>
        </h1>
        <Link to="/teacher/tests/new" className={cn(buttonVariants())}>
          <Plus aria-hidden />
          <Trans>New test</Trans>
        </Link>
      </div>
      {tests.data.data.length === 0 ? (
        <EmptyState
          icon={ClipboardList}
          title={<Trans>No tests yet.</Trans>}
          next={
            <Trans>
              Make one with “New test”: choose a published exam, the time and the students.
            </Trans>
          }
        />
      ) : (
        <TestTable tests={tests.data.data} />
      )}
    </div>
  );
}
