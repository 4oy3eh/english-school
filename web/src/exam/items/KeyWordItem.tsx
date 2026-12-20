import { Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import type { Item } from "../../api/generated/api.ts";
import { Answer, type FieldProps, ItemMeta, TextField } from "./parts.tsx";

/** A key word transformation (one variant of the generated `Item`). */
type KeyWord = Extract<Item, { item_type: "key_word_transformation" }>;

/**
 * A key word transformation as Cambridge prints it: the first sentence,
 * the key word, then the second sentence with the field in its gap and the
 * word limit. `showAnswers` adds the accepted answers, each split into the
 * two halves that earn a mark each (`|`).
 */
export function KeyWordItem({
  item,
  showAnswers,
  ...field
}: FieldProps & { item: KeyWord; showAnswers: boolean }) {
  const { t } = useLingui();
  const ruleId = useId();
  const { min_words: fewest, max_words: most } = item;
  const answers = item.answers
    .map((answer) => `${answer.part_a.join(" / ")} | ${answer.part_b.join(" / ")}`)
    .join(` ${t`or`} `);
  return (
    <div className="flex flex-col gap-2">
      <p className="whitespace-pre-wrap">{item.prompt}</p>
      <p>
        <strong className="font-semibold">{item.key_word}</strong>
      </p>
      <p className="leading-loose whitespace-pre-wrap">
        {item.before_gap}
        <TextField
          {...field}
          className="inline-flex w-64 max-w-full align-baseline"
          aria-label={t`Missing words`}
          aria-describedby={ruleId}
        />
        {item.after_gap}
      </p>
      <p id={ruleId} className="text-muted-foreground">
        <Trans>
          Use between {fewest} and {most} words, including the word given.
        </Trans>
      </p>
      {showAnswers ? (
        <>
          <Answer text={answers} />
          <ItemMeta points={item.points} notes={[t`a mark for each half`]} />
        </>
      ) : null}
    </div>
  );
}
