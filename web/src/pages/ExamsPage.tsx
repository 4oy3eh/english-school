import { Trans, useLingui } from "@lingui/react/macro";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { GraduationCap, SearchX } from "lucide-react";
import { EmptyState } from "@/components/states/EmptyState";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { type ExamSummary, useListExams } from "../api/generated/api.ts";
import { BankFilters } from "../bank/BankFilters.tsx";
import { ContentFolderExams } from "../bank/ContentFolderExams.tsx";
import { ExamActions } from "../bank/ExamActions.tsx";
import { ImportButton } from "../bank/ImportDialog.tsx";
import { type BankSearch, applyBankSearch } from "../bank/bankSearch.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { PAPER_NAMES, minutesText } from "../exam/papers.ts";
import { Loading } from "@/components/states/Loading";
import { ServerProblem, Unreachable } from "@/components/states/Problem";

/** Each paper of an exam with its minutes, one per line. */
function PaperList({ exam }: { exam: ExamSummary }) {
  const { i18n } = useLingui();
  return (
    <ul className="flex flex-col">
      {exam.papers.map((each) => (
        <li key={each.paper} className="whitespace-nowrap">
          {PAPER_NAMES[each.paper]}{" "}
          <span className="text-muted-foreground tabular-nums">
            {minutesText(each.minutes, i18n.locale)}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** One exam in the table: its title a link to its preview, then its menu. */
function ExamRow({ exam }: { exam: ExamSummary }) {
  return (
    <TableRow>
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
      <TableCell className="tabular-nums">
        {exam.year ?? (
          <span className="text-muted-foreground">
            <Trans>no year</Trans>
          </span>
        )}
      </TableCell>
      <TableCell>
        <PaperList exam={exam} />
      </TableCell>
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
      <TableCell className="text-right">
        <ExamActions exam={exam} />
      </TableCell>
    </TableRow>
  );
}

/** The exams as a table. */
function ExamTable({ exams }: { exams: ExamSummary[] }) {
  const { t } = useLingui();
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
          <TableHead>
            <Trans>Year</Trans>
          </TableHead>
          <TableHead>
            <Trans>Papers</Trans>
          </TableHead>
          <TableHead>
            <Trans>Status</Trans>
          </TableHead>
          <TableHead aria-label={t`Actions`} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {exams.map((exam) => (
          <ExamRow key={exam.id} exam={exam} />
        ))}
      </TableBody>
    </Table>
  );
}

/** The search and filters, how many exams they show, and those exams. */
function Bank({ exams }: { exams: ExamSummary[] }) {
  const search = useSearch({ from: "/app/teacher/exams" });
  const navigate = useNavigate({ from: "/teacher/exams" });
  const show = (next: BankSearch) => navigate({ search: next, replace: true });
  const shown = applyBankSearch(exams, search);
  const shownCount = shown.length;
  const totalCount = exams.length;
  return (
    <>
      <BankFilters exams={exams} search={search} onChange={show} />
      <p className="text-muted-foreground" aria-live="polite">
        <Trans>
          Shown: {shownCount} of {totalCount}. Open a draft to preview it and publish it.
        </Trans>
      </p>
      {shown.length === 0 ? (
        <EmptyState
          icon={SearchX}
          title={<Trans>No exam matches the filters.</Trans>}
          next={
            <Button type="button" variant="outline" onClick={() => show({})}>
              <Trans>Clear the filters</Trans>
            </Button>
          }
        />
      ) : (
        <ExamTable exams={shown} />
      )}
    </>
  );
}

/**
 * The exam bank for a teacher: every exam of the school, searched,
 * filtered and sorted, each with its papers and minutes, the import of a
 * new one, and the exams of the school's content folder.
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
  const empty = exams.data.data.length === 0;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h1 className="text-2xl font-semibold">
          <Trans>Exams</Trans>
        </h1>
        {empty ? null : <ImportButton />}
      </div>
      {empty ? (
        <EmptyState
          icon={GraduationCap}
          title={<Trans>No exams yet.</Trans>}
          next={<ImportButton />}
        />
      ) : (
        <Bank exams={exams.data.data} />
      )}
      <ContentFolderExams />
    </div>
  );
}
