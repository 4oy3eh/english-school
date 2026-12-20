import { Trans } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { GraduationCap } from "lucide-react";
import { EmptyState } from "@/components/states/EmptyState";
import { Badge } from "@/components/ui/badge";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { type ExamSummary, useListExams } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";

/** The exams as a table, each title a link to its preview. */
function ExamTable({ exams }: { exams: ExamSummary[] }) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Exam</Trans>
          </TableHead>
          <TableHead>
            <Trans>Level</Trans>
          </TableHead>
          <TableHead className="text-right">
            <Trans>Sections</Trans>
          </TableHead>
          <TableHead>
            <Trans>Status</Trans>
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {exams.map((exam) => (
          <TableRow key={exam.id}>
            <TableCell className="whitespace-normal">
              <Link
                to="/teacher/exams/$examId"
                params={{ examId: String(exam.id) }}
                className="font-medium text-primary underline-offset-4 hover:underline"
              >
                {exam.title}
              </Link>
            </TableCell>
            <TableCell>{LEVEL_NAMES[exam.level]}</TableCell>
            <TableCell className="text-right tabular-nums">{exam.sections}</TableCell>
            <TableCell>
              {exam.status === "draft" ? (
                <Badge variant="outline">
                  <Trans>Draft</Trans>
                </Badge>
              ) : (
                <Badge variant="secondary">
                  <Trans>Published</Trans>
                </Badge>
              )}
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/**
 * The school's exams for a teacher: drafts waiting for a preview and the
 * published ones. Exams are imported with `server import-exam`.
 */
export function ExamsPage() {
  const exams = useListExams();

  if (exams.isPending) {
    return <Loading />;
  }
  if (exams.isError) {
    return <Unreachable />;
  }
  const status: number = exams.data.status;
  if (exams.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  return (
    <div className="flex flex-col gap-4">
      <h1 className="text-2xl font-semibold">
        <Trans>Exams</Trans>
      </h1>
      {exams.data.data.length === 0 ? (
        <EmptyState
          icon={GraduationCap}
          title={<Trans>No exams yet.</Trans>}
          next={
            <Trans>
              Import one with <code>server import-exam</code>.
            </Trans>
          }
        />
      ) : (
        <>
          <p className="text-muted-foreground">
            <Trans>Open a draft to preview it and publish it.</Trans>
          </p>
          <ExamTable exams={exams.data.data} />
        </>
      )}
    </div>
  );
}
