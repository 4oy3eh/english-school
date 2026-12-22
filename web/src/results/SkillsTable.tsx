import { Trans, useLingui } from "@lingui/react/macro";
import { cn } from "cn";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { ScaleOverall, Scale, SkillMarks, ScaleStanding } from "../api/generated/api.ts";
import { SkillName } from "../exam/ExamSection.tsx";
import { marksText, percentText, totalOf } from "./marks.ts";

/** Cells wrap their text (the table's default does not), so the table fits a phone. */
const WRAP = "whitespace-normal";

/**
 * A work's marks by skill and over them all; for an exam with a Cambridge
 * scale, also each skill's approximate scale score and CEFR level, the
 * overall one, and under the table what the scale is and is not.
 */
export function SkillsTable({ skills, scale }: { skills: SkillMarks[]; scale: Scale | null }) {
  const total = totalOf(skills);
  if (total === undefined) {
    return null;
  }
  const standing = (skill: SkillMarks) =>
    scale?.skills.find((each) => each.skill === skill.skill)?.standing;
  return (
    <div className="flex max-w-3xl flex-col gap-2">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead className={WRAP}>
              <Trans>Skill</Trans>
            </TableHead>
            <TableHead className={WRAP}>
              <Trans>Marks</Trans>
            </TableHead>
            {scale ? (
              <>
                <TableHead className={WRAP}>
                  <Trans>Cambridge scale</Trans>
                </TableHead>
                <TableHead className={WRAP}>
                  <Trans>CEFR level</Trans>
                </TableHead>
              </>
            ) : null}
          </TableRow>
        </TableHeader>
        <TableBody>
          {skills.map((skill) => (
            <TableRow key={skill.skill}>
              <TableCell className={WRAP}>
                <SkillName skill={skill.skill} />
              </TableCell>
              <TableCell className={WRAP}>
                <MarksText awarded={skill.awarded} max={skill.max} />
              </TableCell>
              {scale ? <StandingCells standing={standing(skill)} lowest={scale.lowest} /> : null}
            </TableRow>
          ))}
          <TableRow className="font-medium">
            <TableCell className={WRAP}>
              <Trans>Total</Trans>
            </TableCell>
            <TableCell className={WRAP}>
              <MarksText awarded={total.awarded} max={total.max} />
            </TableCell>
            {scale ? <OverallCells overall={scale.overall} lowest={scale.lowest} /> : null}
          </TableRow>
        </TableBody>
      </Table>
      {scale ? <ScaleNote scale={scale} /> : null}
    </div>
  );
}

/** Marks with their share: "23 of 30 · 77 %". */
function MarksText({ awarded, max }: { awarded: number; max: number }) {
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

/** A skill's scale score and CEFR level, or why it has none. */
function StandingCells({
  standing,
  lowest,
}: {
  standing: ScaleStanding | undefined;
  lowest: number;
}) {
  switch (standing?.kind) {
    case "scored":
      return <ScoreCells score={standing.score} cefr={standing.cefr} />;
    case "below":
      return (
        <TableCell colSpan={2} className={WRAP}>
          <Trans>below {lowest}</Trans>
        </TableCell>
      );
    case "waiting":
      return (
        <TableCell colSpan={2} className={WRAP}>
          <Trans>after the marking</Trans>
        </TableCell>
      );
    case undefined:
      // A skill the exam's tables do not have, such as Use of English at A2 Key.
      return (
        <TableCell colSpan={2} className={cn(WRAP, "text-muted-foreground")}>
          —
        </TableCell>
      );
  }
}

/** The overall scale score and CEFR level, or why there is none. */
function OverallCells({ overall, lowest }: { overall: ScaleOverall; lowest: number }) {
  switch (overall.kind) {
    case "scored":
      return <ScoreCells score={overall.score} cefr={overall.cefr} />;
    case "waiting":
      return (
        <TableCell colSpan={2} className={WRAP}>
          <Trans>after the marking</Trans>
        </TableCell>
      );
    case "below":
      return (
        <TableCell colSpan={2} className={WRAP}>
          <Trans>none: a skill is below {lowest}</Trans>
        </TableCell>
      );
    case "not_every_skill":
      return (
        <TableCell colSpan={2} className={WRAP}>
          <Trans>none: the test left out a skill</Trans>
        </TableCell>
      );
  }
}

/** A score and its CEFR level; a dash below the exam's lowest level. */
function ScoreCells({ score, cefr }: { score: number; cefr?: string | null }) {
  return (
    <>
      <TableCell className={cn(WRAP, "tabular-nums")}>{score}</TableCell>
      <TableCell className={WRAP}>
        {cefr ?? <span className="text-muted-foreground">—</span>}
      </TableCell>
    </>
  );
}

/** What the scale scores are: approximate, from practice-test tables, no Speaking. */
function ScaleNote({ scale }: { scale: Scale }) {
  const { lowest, highest } = scale;
  return (
    <p className="max-w-lg text-sm text-muted-foreground">
      <Trans>
        Cambridge English Scale, approximate: converted by Cambridge’s tables for practice tests
        (this exam reports {lowest} to {highest}). A guide to the level, not a forecast of the
        exam’s result. The overall score leaves out Speaking, which is not taken here.
      </Trans>
    </p>
  );
}
