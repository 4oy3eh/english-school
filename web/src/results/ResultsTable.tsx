import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { Link } from "@tanstack/react-router";
import { CircleCheck, PenLine } from "lucide-react";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { ReportedSkill, SkillMarks, StudentResult } from "../api/generated/api.ts";
import { AttemptState } from "../assignments/GiveTime.tsx";
import { SkillName } from "../exam/ExamSection.tsx";
import { ConfidenceMark } from "./ClaudeFlags.tsx";
import { SeverityMark } from "./flags.tsx";
import { marksText, percentText, totalOf, waitingFirst } from "./marks.ts";

/**
 * A test's students, the work that waits for the teacher first: each with
 * where the work stands and the strongest signal of their behaviour, the marks over every skill and, from `lg` up, a
 * column per skill. A started student's name opens their work.
 */
export function ResultsTable({ testId, results }: { testId: number; results: StudentResult[] }) {
  const skills = skillsOf(results);
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>
            <Trans>Student</Trans>
          </TableHead>
          <TableHead>
            <Trans>Where it stands</Trans>
          </TableHead>
          <TableHead>
            <Trans>Marks</Trans>
          </TableHead>
          {skills.map((skill) => (
            <TableHead key={skill} className="hidden lg:table-cell">
              <SkillName skill={skill} />
            </TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {waitingFirst(results).map((result) => (
          <ResultRow key={result.student_id} testId={testId} result={result} skills={skills} />
        ))}
      </TableBody>
    </Table>
  );
}

/** Every skill any student has marks in, in the order they come. */
function skillsOf(results: StudentResult[]): ReportedSkill[] {
  const skills: ReportedSkill[] = [];
  for (const skill of results.flatMap((result) => result.skills)) {
    if (!skills.includes(skill.skill)) {
      skills.push(skill.skill);
    }
  }
  return skills;
}

/** One student: the name, the state, the marks and the marks per skill. */
function ResultRow({
  testId,
  result,
  skills,
}: {
  testId: number;
  result: StudentResult;
  skills: ReportedSkill[];
}) {
  const total = totalOf(result.skills);
  return (
    <TableRow>
      <TableCell className="whitespace-normal">
        {result.attempt === null || result.attempt === undefined ? (
          <span className="font-medium">{result.username}</span>
        ) : (
          <Link
            to="/teacher/tests/$testId/results/$studentId"
            params={{ testId: String(testId), studentId: String(result.student_id) }}
            className="font-medium text-primary underline-offset-4 hover:underline"
          >
            {result.username}
          </Link>
        )}
      </TableCell>
      <TableCell className="whitespace-normal">
        <span className="flex flex-col gap-1">
          <WorkStateText result={result} />
          {result.flag ? <SeverityMark severity={result.flag} /> : null}
          {result.claude_flag ? <ConfidenceMark confidence={result.claude_flag} /> : null}
        </span>
      </TableCell>
      <TableCell className="whitespace-normal">
        {total === undefined ? (
          <span className="text-muted-foreground">—</span>
        ) : (
          <Total {...total} />
        )}
      </TableCell>
      {skills.map((skill) => (
        <TableCell key={skill} className="hidden lg:table-cell">
          <SkillCell marks={result.skills.find((each) => each.skill === skill)} />
        </TableCell>
      ))}
    </TableRow>
  );
}

/** Where a student's work stands, with an icon once the time stopped. */
function WorkStateText({ result }: { result: StudentResult }) {
  const waiting = result.waiting;
  switch (result.state) {
    case "not_started":
    case "answering":
      return <AttemptState attempt={result.attempt ?? undefined} />;
    case "waiting":
      return (
        <span className="inline-flex items-center gap-1">
          <PenLine aria-hidden className="size-4 shrink-0 text-warning" />
          <Plural
            value={waiting}
            one="# task waits for your marks"
            other="# tasks wait for your marks"
          />
        </span>
      );
    case "marked":
      return (
        <span className="inline-flex items-center gap-1">
          <CircleCheck aria-hidden className="size-4 shrink-0 text-success" />
          <Trans>marked</Trans>
        </span>
      );
  }
}

/** Marks over every skill: "23 of 40 · 58 %". */
function Total({ awarded, max }: { awarded: number; max: number }) {
  const { i18n } = useLingui();
  const given = marksText(awarded, i18n.locale);
  const most = marksText(max, i18n.locale);
  const percent = percentText(awarded, max, i18n.locale);
  return (
    <span className="tabular-nums">
      <Trans>
        {given} of {most} · {percent}
      </Trans>
    </span>
  );
}

/** One skill's marks, or a dash when the student has none in it. */
function SkillCell({ marks }: { marks: SkillMarks | undefined }) {
  const { i18n } = useLingui();
  if (marks === undefined) {
    return <span className="text-muted-foreground">—</span>;
  }
  const given = marksText(marks.awarded, i18n.locale);
  const most = marksText(marks.max, i18n.locale);
  return (
    <span className="tabular-nums">
      <Trans>
        {given} of {most}
      </Trans>
    </span>
  );
}
