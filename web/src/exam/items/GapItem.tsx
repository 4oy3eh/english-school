import { Plural, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import type { Item } from "../../api/generated/api.ts";
import { type FieldProps, Images, ItemMeta, PromptedField, TextField } from "./parts.tsx";

/** A gap-fill question (one variant of the generated `Item`). */
type GapFill = Extract<Item, { item_type: "gap_fill" }>;

/**
 * A gap: its prompt and picture, a text field with the word to form beside
 * it, and the word limit. `showAnswers` adds the accepted answers, the
 * partial ones with their marks, and the item's marks.
 */
export function GapItem({
  examId,
  item,
  showAnswers,
  ...field
}: FieldProps & { examId: number; item: GapFill; showAnswers: boolean }) {
  const { t } = useLingui();
  const limitId = useId();
  const misspellings = item.accepted_variants.length
    ? ` (${t`also`}: ${item.accepted_variants.join(", ")})`
    : "";
  const partialMarks = item.partial_points ?? item.points / 2;
  return (
    <PromptedField
      name={field.name}
      prompt={item.prompt}
      answer={showAnswers ? item.accepted.join(" / ") + misspellings : undefined}
      after={
        showAnswers ? (
          <>
            {item.partial.length ? (
              <p>
                <Plural
                  value={partialMarks}
                  one="Partly right, # mark:"
                  other="Partly right, # marks:"
                />{" "}
                <strong className="font-semibold">{item.partial.join(" / ")}</strong>
              </p>
            ) : null}
            <ItemMeta points={item.points} />
          </>
        ) : null
      }
    >
      {item.image ? <Images examId={examId} names={[item.image]} /> : null}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <TextField
          {...field}
          numeric={item.numeric}
          {...(item.max_words ? { "aria-describedby": limitId } : {})}
        />
        {item.stem_word ? <strong className="font-semibold">{item.stem_word}</strong> : null}
      </div>
      {item.max_words ? (
        <p id={limitId} className="text-muted-foreground">
          <Plural
            value={item.max_words}
            one="Use no more than # word."
            other="Use no more than # words."
          />
        </p>
      ) : null}
    </PromptedField>
  );
}
