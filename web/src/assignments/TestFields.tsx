import { Trans, useLingui } from "@lingui/react/macro";
import { RotateCcw } from "lucide-react";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { type ExamOption, type Paper, TestKind } from "../api/generated/api.ts";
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
  locked,
  onChange,
}: {
  draft: TestDraft;
  standard: number;
  locked: boolean;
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
        disabled={locked}
        value={typed}
        onChange={(event) => onChange({ minutes: event.target.value })}
      />
      {locked || draft.minutes === null || Number(draft.minutes) === standard ? (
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

/**
 * The readable part of a window test's link (`a2-0900` in
 * `winter-2026/a2-0900-green-apple`): empty for the exam's level. A new
 * name gives the test a new link; the server adds the season and two
 * random words.
 */
export function LinkNameField({ draft, onChange }: { draft: TestDraft; onChange: ChangeDraft }) {
  return (
    <div className="flex flex-col gap-2 sm:w-96">
      <TextField
        id="test-link-name"
        label={<Trans>Name in the students' link</Trans>}
        aria-describedby="test-link-name-hint"
        spellCheck={false}
        value={draft.linkName}
        onChange={(event) => onChange({ linkName: event.target.value })}
      />
      <p id="test-link-name-hint" className="text-sm text-muted-foreground">
        <Trans>
          Latin letters, digits and dashes, such as a2-0900. Empty: the exam's level. A new name
          makes a new link.
        </Trans>
      </p>
    </div>
  );
}

/**
 * How the students sit the test: in a window, each when they like with
 * the full minutes, or on site, everyone at once from one start. Once a
 * student started, it stays.
 */
export function KindField({
  draft,
  locked,
  onChange,
}: {
  draft: TestDraft;
  locked: boolean;
  onChange: ChangeDraft;
}) {
  const { t } = useLingui();
  return (
    <fieldset className="flex flex-col gap-2">
      <legend id="test-kind" className="mb-2 text-sm font-medium">
        <Trans>How students sit it</Trans>
      </legend>
      <RadioGroup
        aria-labelledby="test-kind"
        disabled={locked}
        value={draft.kind}
        onValueChange={(kind) =>
          onChange({ kind: kind === TestKind.on_site ? kind : TestKind.window })
        }
      >
        <Label className="items-start leading-normal font-normal has-data-disabled:opacity-50">
          <RadioGroupItem value={TestKind.window} className="mt-1" />
          {t`In a window: each student starts when they like and gets the full time.`}
        </Label>
        <Label className="items-start leading-normal font-normal has-data-disabled:opacity-50">
          <RadioGroupItem value={TestKind.on_site} className="mt-1" />
          {t`On site: everyone starts at once and finishes at the same time.`}
        </Label>
      </RadioGroup>
    </fieldset>
  );
}

/**
 * When everyone starts an on-site test: a time, or empty for "Start now"
 * in the tests' list. Once a student joined, it stays.
 */
export function StartField({
  draft,
  locked,
  onChange,
}: {
  draft: TestDraft;
  locked: boolean;
  onChange: ChangeDraft;
}) {
  return (
    <div className="flex flex-col gap-2">
      <TextField
        id="test-starts"
        label={<Trans>Starts</Trans>}
        className="w-64"
        type="datetime-local"
        disabled={locked}
        aria-describedby="test-starts-hint"
        value={draft.startsAt}
        onChange={(event) => onChange({ startsAt: event.target.value })}
      />
      <p id="test-starts-hint" className="text-muted-foreground">
        {locked ? (
          <Trans>A student has joined, so the start and the minutes stay.</Trans>
        ) : (
          <Trans>Leave it empty to start the test with "Start now" in the tests' list.</Trans>
        )}
      </p>
    </div>
  );
}
