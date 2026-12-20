import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import type { Item } from "../../api/generated/api.ts";
import { type FieldProps, ItemMeta, NotInLesson } from "./parts.tsx";
import { useDraft } from "./useDraft.ts";

/** A writing task (one variant of the generated `Item`). */
type Writing = Extract<Item, { item_type: "open_writing" }>;

/** Words in a text: runs of characters between spaces, as Cambridge counts. */
function countWords(text: string): number {
  return text.split(/\s+/u).filter(Boolean).length;
}

/**
 * A writing task: the task, its points and the fewest words, then a text
 * area with a live word count (as on the Cambridge digital exam). Without
 * `takesAnswer` (a lesson) the text area is left out. `showAnswers` adds
 * the marking guide, the marks and who marks it.
 */
export function WritingItem({
  item,
  showAnswers,
  takesAnswer,
  ...field
}: FieldProps & { item: Writing; showAnswers: boolean; takesAnswer: boolean }) {
  return (
    <div className="flex flex-col gap-2">
      {item.optional ? (
        <p className="text-muted-foreground">
          <Trans>Choose one of the tasks in this part.</Trans>
        </p>
      ) : null}
      {takesAnswer ? (
        <Label
          htmlFor={field.name}
          className="block leading-normal font-normal whitespace-pre-wrap"
        >
          {item.prompt}
        </Label>
      ) : (
        <p className="whitespace-pre-wrap">{item.prompt}</p>
      )}
      {item.bullet_points.length ? (
        <ul className="list-disc pl-6">
          {item.bullet_points.map((point) => (
            <li key={point}>{point}</li>
          ))}
        </ul>
      ) : null}
      <p>
        <Plural
          value={item.word_min}
          one="Write at least # word."
          other="Write at least # words."
        />
      </p>
      {takesAnswer ? <WritingArea {...field} /> : <NotInLesson />}
      {showAnswers ? <MarkingGuide item={item} /> : null}
    </div>
  );
}

/** The text area of a writing task with its word count under it. */
function WritingArea({ name, value, onChange, disabled }: FieldProps) {
  const countId = useId();
  const { draft, type, commit } = useDraft(value, onChange);
  return (
    <>
      <Textarea
        id={name}
        name={name}
        spellCheck={false}
        disabled={disabled}
        value={draft}
        className="min-h-40"
        aria-describedby={countId}
        onChange={(event) => type(event.target.value)}
        onBlur={commit}
      />
      <p id={countId} className="text-muted-foreground">
        <Plural value={countWords(draft)} one="# word" other="# words" />
      </p>
    </>
  );
}

/** The teacher's part of a writing task: the guide, the marks, who marks. */
function MarkingGuide({ item }: { item: Writing }) {
  const { t } = useLingui();
  const marker =
    item.grade_mode === "llm" ? t`marked by AI, checked by the teacher` : t`marked by the teacher`;
  return (
    <>
      <p className="whitespace-pre-wrap">
        <Trans>Marking guide:</Trans> {item.rubric}
      </p>
      <ItemMeta points={item.points} notes={[marker]} />
    </>
  );
}
