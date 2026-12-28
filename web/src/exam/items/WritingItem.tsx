import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { type FieldProps, ItemMeta, type KeyedOf, NotInLesson, type PublicOf } from "./parts.tsx";
import { useDraft } from "./useDraft.ts";
import { countWords } from "./words.ts";

/**
 * A writing task: the task, its points and the fewest words, then a text
 * area with a live word count (as on the Cambridge digital exam). Without
 * `takesAnswer` (a lesson) the text area is left out. `keyed` (the task with its guide) adds
 * the marking guide, the marks and who marks it.
 */
export function WritingItem({
  item,
  keyed,
  takesAnswer,
  ...field
}: FieldProps & {
  item: PublicOf<"open_writing">;
  keyed: KeyedOf<"open_writing"> | undefined;
  takesAnswer: boolean;
}) {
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
      {keyed ? <MarkingGuide item={keyed} /> : null}
    </div>
  );
}

/**
 * The text area of a writing task with its word count under it; like
 * `TextField`, it asks the keyboard for no suggestions, autocorrect,
 * capitals or spelling marks.
 */
function WritingArea({ name, value, onChange, disabled, readOnly = false }: FieldProps) {
  const countId = useId();
  const { draft, type, commit } = useDraft(value, onChange);
  return (
    <>
      <Textarea
        id={name}
        name={name}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
        disabled={disabled && !readOnly}
        readOnly={readOnly}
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
function MarkingGuide({ item }: { item: KeyedOf<"open_writing"> }) {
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
