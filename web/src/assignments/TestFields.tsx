import { Trans, useLingui } from "@lingui/react/macro";
import { RotateCcw } from "lucide-react";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import type { ExamOption, Paper } from "../api/generated/api.ts";
import { PAPER_NAMES, minutesText } from "../exam/papers.ts";
import { MAX_MINUTES, type TestDraft, validMinutes } from "./draft.ts";

/** A change to some fields of the draft. */
export type ChangeDraft = (patch: Partial<TestDraft>) => void;

/**
 * The exam of a test and its papers. Once a student started, both stay:
 * the attempt is on them.
 */
export function ExamFields({
  draft,
  exams,
  locked,
  onChange,
}: {
  draft: TestDraft;
  exams: Record<string, ExamOption>;
  locked: boolean;
  onChange: ChangeDraft;
}) {
  const { t } = useLingui();
  const titles: Record<string, string> = draft.examId === null ? { "": t`Choose an exam` } : {};
  for (const [id, exam] of Object.entries(exams)) {
    titles[id] = exam.title;
  }
  const pick = (id: string) => {
    const exam = exams[id];
    if (exam !== undefined) {
      onChange({ examId: exam.id, papers: exam.papers.map((paper) => paper.paper), minutes: null });
    }
  };
  return (
    <>
      <SelectField
        id="test-exam"
        label={<Trans>Exam</Trans>}
        items={titles}
        value={draft.examId === null ? "" : String(draft.examId)}
        onPick={pick}
        disabled={locked}
        className="w-full sm:w-96"
      />
      <PaperChecks
        exam={draft.examId === null ? undefined : exams[String(draft.examId)]}
        papers={draft.papers}
        locked={locked}
        onPapers={(papers) => onChange({ papers, minutes: null })}
      />
      {locked ? (
        <p className="text-muted-foreground">
          <Trans>A student has started, so the exam and its papers stay.</Trans>
        </p>
      ) : null}
    </>
  );
}

/** A checkbox per paper of the exam, with the exam's minutes for it. */
function PaperChecks({
  exam,
  papers,
  locked,
  onPapers,
}: {
  exam: ExamOption | undefined;
  papers: Paper[];
  locked: boolean;
  onPapers: (papers: Paper[]) => void;
}) {
  const { i18n } = useLingui();
  if (exam === undefined) {
    return null;
  }
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Papers</Trans>
      </legend>
      {exam.papers.map(({ paper, minutes }) => (
        <Label key={paper} className="font-normal has-data-disabled:opacity-50">
          <Checkbox
            checked={papers.includes(paper)}
            disabled={locked}
            onCheckedChange={(checked) =>
              onPapers(checked ? [...papers, paper] : papers.filter((each) => each !== paper))
            }
          />
          {PAPER_NAMES[paper]} · {minutesText(minutes, i18n.locale)}
        </Label>
      ))}
    </fieldset>
  );
}

/**
 * The whole test's minutes: the exam's minutes of the chosen papers unless
 * the teacher types others, and a button back to them.
 */
export function MinutesField({
  draft,
  standard,
  onChange,
}: {
  draft: TestDraft;
  standard: number;
  onChange: ChangeDraft;
}) {
  const { i18n } = useLingui();
  const examTime = minutesText(standard, i18n.locale);
  const typed = draft.minutes ?? String(standard);
  return (
    <div className="flex flex-wrap items-end gap-4">
      <TextField
        id="test-minutes"
        label={<Trans>Minutes for the whole test</Trans>}
        className="w-56"
        type="number"
        inputMode="numeric"
        min={1}
        max={MAX_MINUTES}
        aria-invalid={draft.minutes !== null && !validMinutes(draft.minutes, 1)}
        value={typed}
        onChange={(event) => onChange({ minutes: event.target.value })}
      />
      {draft.minutes === null || Number(draft.minutes) === standard ? (
        <p className="pb-2 text-muted-foreground">
          <Trans>The exam's time.</Trans>
        </p>
      ) : (
        <Button type="button" variant="outline" onClick={() => onChange({ minutes: null })}>
          <RotateCcw aria-hidden />
          <Trans>Use the exam's time: {examTime}</Trans>
        </Button>
      )}
    </div>
  );
}

/** When students may join: from the opening time until the closing time. */
export function WindowFields({ draft, onChange }: { draft: TestDraft; onChange: ChangeDraft }) {
  return (
    <div className="flex flex-wrap gap-4">
      <TextField
        id="test-opens"
        label={<Trans>Opens</Trans>}
        type="datetime-local"
        required
        value={draft.opensAt}
        onChange={(event) => onChange({ opensAt: event.target.value })}
      />
      <TextField
        id="test-closes"
        label={<Trans>Closes</Trans>}
        type="datetime-local"
        required
        min={draft.opensAt}
        value={draft.closesAt}
        onChange={(event) => onChange({ closesAt: event.target.value })}
      />
    </div>
  );
}
