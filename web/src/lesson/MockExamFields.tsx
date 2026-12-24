import { Trans, useLingui } from "@lingui/react/macro";
import { TextField } from "@/components/TextField";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import type { Paper, PaperMinutes } from "../api/generated/api.ts";
import { MAX_MINUTES, validMinutes } from "../assignments/draft.ts";
import { type MockExam, paperMinutes } from "./mockExam.ts";
import { PAPER_NAMES, minutesText } from "../exam/papers.ts";

/**
 * The papers, the minutes and who leads the parts of a mock exam. Its
 * time starts with "Start now" in the lesson.
 */
export function MockExamFields({
  papers,
  mock,
  onChange,
}: {
  papers: PaperMinutes[];
  mock: MockExam;
  onChange: (mock: MockExam) => void;
}) {
  const { i18n } = useLingui();
  const standard = paperMinutes(papers, mock.papers);
  const choose = (paper: Paper, chosen: boolean) =>
    onChange({
      ...mock,
      minutes: null,
      papers: chosen ? [...mock.papers, paper] : mock.papers.filter((each) => each !== paper),
    });
  return (
    <div className="flex flex-col gap-4">
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-2 text-muted-foreground">
          <Trans>Papers</Trans>
        </legend>
        {papers.map(({ paper, minutes }) => (
          <Label key={paper} className="font-normal">
            <Checkbox
              checked={mock.papers.includes(paper)}
              onCheckedChange={(checked) => choose(paper, checked)}
            />
            {PAPER_NAMES[paper]} · {minutesText(minutes, i18n.locale)}
          </Label>
        ))}
      </fieldset>
      <TextField
        id="mock-minutes"
        label={<Trans>Minutes for the whole test</Trans>}
        className="w-56"
        type="number"
        inputMode="numeric"
        min={1}
        max={MAX_MINUTES}
        aria-invalid={mock.minutes !== null && !validMinutes(mock.minutes, 1)}
        value={mock.minutes ?? String(standard)}
        onChange={(event) => onChange({ ...mock, minutes: event.target.value })}
      />
      <Label className="font-normal leading-normal">
        <Checkbox
          checked={mock.teacherPaced}
          onCheckedChange={(checked) => onChange({ ...mock, teacherPaced: checked })}
        />
        <Trans>You lead the parts: students answer only in the part you show</Trans>
      </Label>
      <p className="text-muted-foreground">
        <Trans>The time starts when you press "Start now" in the lesson.</Trans>
      </p>
    </div>
  );
}
