import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { EllipsisVertical, Link2, MonitorPlay, PenLine, Pencil, Play, Trash2 } from "lucide-react";
import { useState } from "react";
import { cn } from "cn";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Badge } from "@/components/ui/badge";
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
import {
  type Assignment,
  TestKind,
  getListAssignmentsQueryKey,
  useDeleteAssignment,
  useOpenTestLesson,
} from "../api/generated/api.ts";
import { minutesText } from "../exam/papers.ts";
import { canStartNow } from "./onSite.ts";
import { PickLinkDialog } from "./PickLink.tsx";
import { StartNowDialog } from "./StartNow.tsx";
import { scheduleText } from "./times.ts";

/** The tests with their exam, window, minutes and students, and a menu each. */
export function TestTable({ tests }: { tests: Assignment[] }) {
  const { t } = useLingui();
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Test</Trans>
          </TableHead>
          <TableHead>
            <Trans>When</Trans>
          </TableHead>
          <TableHead className="hidden md:table-cell">
            <Trans>Students</Trans>
          </TableHead>
          <TableHead aria-label={t`Actions`} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {tests.map((test) => (
          <TestRow key={test.id} test={test} />
        ))}
      </TableBody>
    </Table>
  );
}

/**
 * One test: its title (a link to its form) over its exam, its window or
 * start over its minutes, and how many started. On a phone the students go under the
 * exam, so the table needs no sideways scroll.
 */
function TestRow({ test }: { test: Assignment }) {
  const { i18n } = useLingui();
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        <Link
          to="/teacher/tests/$testId"
          params={{ testId: String(test.id) }}
          className="font-medium text-primary underline-offset-4 hover:underline"
        >
          {test.title}
        </Link>
        <div className="text-muted-foreground">{test.exam_title}</div>
        <div className="md:hidden">
          <StartedCount test={test} />
        </div>
        {test.exam_published ? null : (
          <Badge variant="outline">
            <Trans>exam not published</Trans>
          </Badge>
        )}
      </TableCell>
      <TableCell className="whitespace-normal">
        <ScheduleCell test={test} />
        <div className="text-muted-foreground">
          {minutesText(test.minutes ?? test.exam_minutes, i18n.locale)}
        </div>
      </TableCell>
      <TableCell className="hidden whitespace-normal md:table-cell">
        <StartedCount test={test} />
      </TableCell>
      <TableCell className="text-right">
        <TestActions test={test} />
      </TableCell>
    </TableRow>
  );
}

/** When the test is sat: its window, or on site its start or that the teacher starts it. */
function ScheduleCell({ test }: { test: Assignment }) {
  const { i18n } = useLingui();
  const when = scheduleText(test, i18n.locale);
  if (test.kind === TestKind.window) {
    return <div>{when}</div>;
  }
  return (
    <div>
      {when === null ? (
        <Trans>On site, when you start it</Trans>
      ) : (
        <Trans>On site, from {when}</Trans>
      )}
    </div>
  );
}

/**
 * How many of the test's students started, or that it has none, and a
 * link to the results that says how many works wait for the teacher.
 */
function StartedCount({ test }: { test: Assignment }) {
  const total = test.students.length;
  const started = test.students.filter((student) => student.attempt !== null).length;
  const waiting = test.students.filter((student) => student.waits_for_marks).length;
  if (total === 0) {
    return (
      <span className="text-muted-foreground">
        <Trans>no students</Trans>
      </span>
    );
  }
  return (
    <div className="flex flex-col">
      <span>
        <Trans>
          Started: {started} of {total}
        </Trans>
      </span>
      {started > 0 ? (
        <Link
          to="/teacher/tests/$testId/results"
          params={{ testId: String(test.id) }}
          className="inline-flex items-center gap-1 text-primary underline-offset-4 hover:underline"
        >
          {waiting > 0 ? (
            <>
              <PenLine aria-hidden className="size-4 shrink-0" />
              <Plural value={waiting} one="Results: # to mark" other="Results: # to mark" />
            </>
          ) : (
            <Trans>Results</Trans>
          )}
        </Link>
      ) : null}
    </div>
  );
}

/**
 * Opens the lesson of an on-site test, or the one open on it, and goes to
 * its live screen: the start, the speaker and checking together are there.
 */
function useOpenTestLessonAndGo() {
  const navigate = useNavigate();
  return useOpenTestLesson({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200 || response.status === 201) {
          await navigate({
            to: "/lessons/$lessonId",
            params: { lessonId: String(response.data.id) },
          });
        }
      },
    },
  });
}

/**
 * The menu of one test: on site its lesson and "Start now", in a window the
 * students' link, edit it, delete it (starting and deleting ask first).
 */
function TestActions({ test }: { test: Assignment }) {
  const { t, i18n } = useLingui();
  const navigate = useNavigate();
  const openLesson = useOpenTestLessonAndGo();
  const lessonFailed =
    openLesson.isError ||
    (openLesson.data !== undefined &&
      openLesson.data.status !== 200 &&
      openLesson.data.status !== 201);
  const [deleting, setDeleting] = useState(false);
  const [starting, setStarting] = useState(false);
  const [linking, setLinking] = useState(false);
  // When the menu opened: whether the test may still start is read then.
  const [openedAt, setOpenedAt] = useState<Date | null>(null);
  const title = test.title;
  return (
    <>
      <DropdownMenu onOpenChange={(open) => setOpenedAt(open ? new Date() : null)}>
        <DropdownMenuTrigger
          aria-label={t`Actions for ${title}`}
          className={cn(buttonVariants({ variant: "ghost", size: "icon" }))}
        >
          <EllipsisVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent className="min-w-48">
          {test.kind === TestKind.on_site && test.exam_published ? (
            <DropdownMenuItem onClick={() => openLesson.mutate({ id: test.id })}>
              <MonitorPlay aria-hidden />
              <Trans>Open the lesson</Trans>
            </DropdownMenuItem>
          ) : null}
          {test.kind === TestKind.window ? (
            <DropdownMenuItem onClick={() => setLinking(true)}>
              <Link2 aria-hidden />
              <Trans>Students' link</Trans>
            </DropdownMenuItem>
          ) : null}
          {openedAt !== null && canStartNow(test, openedAt.getTime()) ? (
            <DropdownMenuItem onClick={() => setStarting(true)}>
              <Play aria-hidden />
              <Trans>Start now</Trans>
            </DropdownMenuItem>
          ) : null}
          <DropdownMenuItem
            onClick={() =>
              void navigate({ to: "/teacher/tests/$testId", params: { testId: String(test.id) } })
            }
          >
            <Pencil aria-hidden />
            <Trans>Edit</Trans>
          </DropdownMenuItem>
          <DropdownMenuItem variant="destructive" onClick={() => setDeleting(true)}>
            <Trash2 aria-hidden />
            <Trans>Delete</Trans>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <StartNowDialog
        test={test}
        minutes={minutesText(test.minutes ?? test.exam_minutes, i18n.locale)}
        open={starting}
        onOpenChange={setStarting}
      />
      <DeleteTestDialog test={test} open={deleting} onOpenChange={setDeleting} />
      <PickLinkDialog test={test} open={linking} onOpenChange={setLinking} />
      {lessonFailed ? (
        <p role="alert" className="text-destructive">
          <Trans>The lesson did not open. Reload the page and try again.</Trans>
        </p>
      ) : null}
    </>
  );
}

/** Asks before deleting a test; one a student started stays. */
function DeleteTestDialog({
  test,
  open,
  onOpenChange,
}: {
  test: Assignment;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const queryClient = useQueryClient();
  const remove = useDeleteAssignment({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          onOpenChange(false);
          await queryClient.invalidateQueries({ queryKey: getListAssignmentsQueryKey() });
        }
      },
    },
  });
  const status = remove.data?.status;
  const title = test.title;
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(next) => (remove.reset(), onOpenChange(next))}
      title={<Trans>Delete the test {title}?</Trans>}
      text={<Trans>Its students will not see it any more. The exam stays in the bank.</Trans>}
      keep={<Trans>Keep the test</Trans>}
      act={<Trans>Delete the test</Trans>}
      pending={remove.isPending}
      problem={
        status === 409 ? (
          <Trans>A student has started this test, so it stays.</Trans>
        ) : remove.isError || (status !== undefined && status !== 204) ? (
          <Trans>The test was not deleted. Reload the page.</Trans>
        ) : null
      }
      onAct={() => remove.mutate({ id: test.id })}
    />
  );
}
