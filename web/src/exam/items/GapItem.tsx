import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import {
  type FieldProps,
  QuestionImage,
  ItemMeta,
  type KeyedOf,
  PromptedField,
  type PublicOf,
  TextField,
} from "./parts.tsx";

/**
 * The gap of a prompt that holds it ("Name of farm: Sunny ___"): three or
 * more underscores or dots, or an ellipsis. A prompt with one gap shows
 * its field there, in the line; any other prompt is the field's label.
 */
const PROMPT_GAP = /_{3,}|\.{3,}|…/gu;

/** The prompt's text before and after its one gap; none for no gap or several. */
function splitPrompt(prompt: string): [string, string] | undefined {
  const gaps = [...prompt.matchAll(PROMPT_GAP)];
  const [gap] = gaps;
  if (gap === undefined || gaps.length > 1) {
    return undefined;
  }
  return [prompt.slice(0, gap.index), prompt.slice(gap.index + gap[0].length)];
}

/**
 * A gap: its prompt and picture, a text field with the word to form beside
 * it, and the word limit. A prompt with one gap in it has the field in that
 * place, on the line ("Name of farm: Sunny [field]"). `keyed` (the question
 * with its key) adds the accepted answers, the partial ones with their
 * marks, the ones marked wrong, whether the teacher checks the rest, and
 * the item's marks.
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
  const inLine = splitPrompt(item.prompt);
  const described = item.max_words ? { "aria-describedby": limitId } : {};
  const input = inLine ? (
    <p className="leading-loose whitespace-pre-wrap">
      {inLine[0]}
      <TextField
        {...field}
        numeric={item.numeric}
        aria-label={item.prompt}
        className="inline-flex w-48 max-w-full align-baseline"
        {...described}
      />
      {inLine[1]}
      {item.stem_word ? <strong className="ml-3 font-semibold">{item.stem_word}</strong> : null}
    </p>
  ) : (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <TextField {...field} numeric={item.numeric} {...described} />
      {item.stem_word ? <strong className="font-semibold">{item.stem_word}</strong> : null}
    </div>
  );
  return (
    <PromptedField
      name={field.name}
      prompt={inLine ? undefined : item.prompt}
      answer={keyed ? gapKey(keyed, t`also`) : undefined}
      after={keyed ? <GapMarks keyed={keyed} /> : null}
    >
      {item.image ? <QuestionImage examId={examId} name={item.image} /> : null}
      {input}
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
      <ItemMeta points={keyed.points} />
    </>
  );
}
