import { Trans } from "@lingui/react/macro";
import { useState } from "react";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { type Exam, type ExamMeta, type Level, setMeta } from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";
import { EditorBlock } from "./EditorBlock.tsx";
import { NumberField } from "./fields.tsx";
import { useAutosave } from "./saves.ts";
import { useRefreshExam } from "./useChange.ts";

/**
 * The draft's title, level and year, saved as the teacher types. A blank
 * title is not sent: the field says it is needed, and "Not saved" stays
 * until it has one.
 */
export function MetaBlock({ exam }: { exam: Exam }) {
  const [meta, setTyped] = useState<ExamMeta>({
    title: exam.title,
    level: exam.level,
    year: exam.year ?? null,
  });
  const refresh = useRefreshExam(exam.id);
  const save = useAutosave("meta", meta, async (value) => {
    if (value.title.trim() === "") {
      return false;
    }
    const response = await setMeta(exam.id, value);
    if (response.status !== 204) {
      return false;
    }
    void refresh();
    return true;
  });
  const blank = meta.title.trim() === "";
  return (
    <section aria-labelledby="meta-heading" className="flex flex-col gap-3">
      <h2 id="meta-heading" className="text-lg font-semibold">
        <Trans>Title, level and year</Trans>
      </h2>
      <EditorBlock save={save}>
        <div className="flex flex-wrap items-end gap-3">
          <TextField
            id="exam-title"
            label={<Trans>Title</Trans>}
            className="min-w-64 flex-1"
            required
            aria-invalid={blank}
            aria-describedby={blank ? "exam-title-needed" : undefined}
            value={meta.title}
            onChange={(event) => setTyped({ ...meta, title: event.target.value })}
          />
          <SelectField
            id="exam-level"
            label={<Trans>Level</Trans>}
            items={LEVEL_NAMES}
            value={meta.level}
            onPick={(level) => setTyped({ ...meta, level: level as Level })}
          />
          <NumberField
            id="exam-year"
            label={<Trans>Year</Trans>}
            optional
            min={1900}
            max={2099}
            value={meta.year}
            onChange={(year) => setTyped({ ...meta, year })}
          />
        </div>
        {blank ? (
          <p id="exam-title-needed" className="text-muted-foreground">
            <Trans>The exam needs a title.</Trans>
          </p>
        ) : null}
      </EditorBlock>
    </section>
  );
}
