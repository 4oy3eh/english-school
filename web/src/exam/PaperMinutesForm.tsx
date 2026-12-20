import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Check } from "lucide-react";
import { type FormEvent, useState } from "react";
import { TextField } from "@/components/TextField";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type Paper,
  type PaperMinutes,
  getGetExamQueryKey,
  getListExamsQueryKey,
  useSetPaperMinutes,
} from "../api/generated/api.ts";
import { PAPER_NAMES, minutesText } from "./papers.ts";

/** Longest a paper may take, as the server checks it. */
const MAX_MINUTES = 600;

/** Whether `text` is whole minutes the server accepts. */
function validMinutes(text: string): boolean {
  const minutes = Number(text);
  return Number.isInteger(minutes) && minutes >= 1 && minutes <= MAX_MINUTES;
}

/** The minutes of one paper, labelled with its Cambridge name. */
function MinutesField({
  paper,
  value,
  onType,
}: {
  paper: Paper;
  value: string;
  onType: (text: string) => void;
}) {
  const paperName = PAPER_NAMES[paper];
  return (
    <TextField
      id={`minutes-${paper}`}
      label={<Trans>{paperName}, minutes</Trans>}
      className="w-44"
      type="number"
      inputMode="numeric"
      min={1}
      max={MAX_MINUTES}
      required
      aria-invalid={!validMinutes(value)}
      value={value}
      onChange={(event) => onType(event.target.value)}
    />
  );
}

/**
 * The minutes of each paper of an exam, as fields the teacher changes and
 * saves together; the whole test takes their sum. A published exam may
 * change too: the minutes are how it is run, not its content.
 */
export function PaperMinutesForm({ examId, papers }: { examId: number; papers: PaperMinutes[] }) {
  const { i18n } = useLingui();
  const queryClient = useQueryClient();
  const [typed, setTyped] = useState(() => papers.map((each) => String(each.minutes)));
  const save = useSetPaperMinutes({
    mutation: {
      onSuccess: async () => {
        await queryClient.invalidateQueries({ queryKey: getGetExamQueryKey(examId) });
        await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
      },
    },
  });
  const valid = typed.every(validMinutes);
  const changed = typed.some((text, index) => Number(text) !== papers[index]?.minutes);
  const total = valid ? typed.reduce((sum, text) => sum + Number(text), 0) : null;
  const wholeTest = minutesText(total ?? 0, i18n.locale);
  const saved = save.data?.status === 204 && !changed;
  const failed = save.isError || (save.data !== undefined && save.data.status !== 204);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const minutes = papers.map((each, index) => ({
      paper: each.paper,
      minutes: Number(typed[index]),
    }));
    save.mutate({ id: examId, data: minutes });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-3" aria-labelledby="paper-minutes">
      <h2 id="paper-minutes" className="text-lg font-semibold">
        <Trans>Papers and minutes</Trans>
      </h2>
      <div className="flex flex-wrap items-end gap-3">
        {papers.map((each, index) => (
          <MinutesField
            key={each.paper}
            paper={each.paper}
            value={typed[index] ?? ""}
            onType={(text) =>
              setTyped((before) => before.map((old, at) => (at === index ? text : old)))
            }
          />
        ))}
        <Button type="submit" variant="outline" disabled={!valid || !changed || save.isPending}>
          <Trans>Save the minutes</Trans>
        </Button>
        {saved ? (
          <output className="flex items-center gap-1 text-muted-foreground">
            <Check aria-hidden className="size-4 text-success" />
            <Trans>Saved</Trans>
          </output>
        ) : null}
      </div>
      <p className="text-muted-foreground">
        {total === null ? (
          <Trans>Each paper takes 1 to 600 minutes.</Trans>
        ) : (
          <Trans>Whole test: {wholeTest}.</Trans>
        )}
      </p>
      {failed ? (
        <Problem>
          <Trans>Saving the minutes failed. Reload the page.</Trans>
        </Problem>
      ) : null}
    </form>
  );
}
