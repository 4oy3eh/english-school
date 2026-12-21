import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import {
  type FieldProps,
  Images,
  ItemMeta,
  type KeyedOf,
  PromptedField,
  type PublicOf,
  TextField,
} from "./parts.tsx";

/**
 * A gap: its prompt and picture, a text field with the word to form beside
 * it, and the word limit. `keyed` (the question with its key) adds the accepted answers, the
 * partial ones with their marks, the ones marked wrong, whether the teacher checks the rest,
 * and the item's marks.
 */
export function GapItem({
  examId,
  item,
  keyed,
  ...field
}: FieldProps & {
  examId: number;
  item: PublicOf<"gap_fill">;
  keyed: KeyedOf<"gap_fill"> | undefined;
}) {
  const { t } = useLingui();
  const limitId = useId();
  return (
    <PromptedField
      name={field.name}
      prompt={item.prompt}
      answer={keyed ? gapKey(keyed, t`also`) : undefined}
      after={keyed ? <GapMarks keyed={keyed} /> : null}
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

/** The accepted answers of a gap and the misspellings also accepted, after `also`. */
function gapKey(keyed: KeyedOf<"gap_fill">, also: string): string {
  const misspellings = keyed.accepted_variants.length
    ? ` (${also}: ${keyed.accepted_variants.join(", ")})`
    : "";
  return keyed.accepted.join(" / ") + misspellings;
}

/**
 * The partly right answers of a gap with their marks, the wrong ones, whether answers not
 * listed go to the teacher, and the gap's marks.
 */
function GapMarks({ keyed }: { keyed: KeyedOf<"gap_fill"> }) {
  const partialMarks = keyed.partial_points ?? keyed.points / 2;
  return (
    <>
      {keyed.partial.length ? (
        <p>
          <Plural value={partialMarks} one="Partly right, # mark:" other="Partly right, # marks:" />{" "}
          <strong className="font-semibold">{keyed.partial.join(" / ")}</strong>
        </p>
      ) : null}
      {keyed.rejected.length ? (
        <p>
          <Trans>Marked wrong:</Trans>{" "}
          <strong className="font-semibold">{keyed.rejected.join(" / ")}</strong>
        </p>
      ) : null}
      {keyed.review_unmatched ? (
        <p>
          <Trans>Answers that are not listed go to the teacher.</Trans>
        </p>
      ) : null}
      <ItemMeta points={keyed.points} />
    </>
  );
}
