import { Trans, useLingui } from "@lingui/react/macro";
import { useId } from "react";
import {
  Answer,
  type FieldProps,
  ItemMeta,
  type KeyedOf,
  type PublicOf,
  TextField,
} from "./parts.tsx";

/**
 * A key word transformation as Cambridge prints it: the first sentence,
 * the key word, then the second sentence with the field in its gap and the
 * word limit. `keyed` (the question with its key) adds the accepted answers, each split into the
 * two halves that earn a mark each (`|`).
 */
export function KeyWordItem({
  item,
  keyed,
  ...field
}: FieldProps & {
  item: PublicOf<"key_word_transformation">;
  keyed: KeyedOf<"key_word_transformation"> | undefined;
}) {
  const { t } = useLingui();
  const ruleId = useId();
  const { min_words: fewest, max_words: most } = item;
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
      {keyed ? (
        <>
          <Answer text={keyWordKey(keyed, t`or`)} />
          <ItemMeta points={keyed.points} notes={[t`a mark for each half`]} />
        </>
      ) : null}
    </div>
  );
}

/** The accepted answers, each as its two halves (`|`), joined by `or`. */
function keyWordKey(keyed: KeyedOf<"key_word_transformation">, or: string): string {
  return keyed.answers
    .map((answer) => `${answer.part_a.join(" / ")} | ${answer.part_b.join(" / ")}`)
    .join(` ${or} `);
}
