import { useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import type { ChoiceOption } from "../../api/generated/api.ts";
import { IMAGE, assetUrl } from "../assets.ts";
import {
  CorrectMark,
  type FieldProps,
  Images,
  ItemMeta,
  type KeyedOf,
  type PublicOf,
} from "./parts.tsx";

/**
 * A single-choice question: its prompt and picture, then one radio per
 * option in the order given. `keyed` (the question with its key) marks the key and adds the
 * marks and whether the options are shuffled for each student. With
 * `ownOrder` (a student's test, options maybe shuffled) the letters follow
 * the order shown, A first; otherwise each option shows its key, which a
 * class and its teacher name. The answer is always the option's key.
 */
export function ChoiceItem({
  examId,
  item,
  keyed,
  ownOrder,
  name,
  value,
  onChange,
  disabled,
}: FieldProps & {
  examId: number;
  item: PublicOf<"single_choice">;
  keyed: KeyedOf<"single_choice"> | undefined;
  ownOrder: boolean;
}) {
  const { t } = useLingui();
  const { prompt, image, options } = item;
  const promptId = useId();
  const correct = keyed?.correct;
  return (
    <div className="flex flex-col gap-2">
      <p id={promptId} className="whitespace-pre-wrap">
        {prompt}
      </p>
      {image ? <Images examId={examId} names={[image]} /> : null}
      <RadioGroup
        name={name}
        aria-labelledby={promptId}
        disabled={disabled}
        value={value}
        onValueChange={(chosen) => onChange(String(chosen))}
      >
        {options.map((option, place) => (
          <Label key={option.key} className="items-start leading-normal font-normal">
            <RadioGroupItem value={option.key} className="mt-1" />
            <span className="flex flex-wrap items-center gap-x-2">
              <OptionContent
                examId={examId}
                option={option}
                letter={ownOrder ? letterAt(place) : option.key}
              />
              {option.key === correct ? <CorrectMark /> : null}
            </span>
          </Label>
        ))}
      </RadioGroup>
      {keyed ? (
        <ItemMeta
          points={keyed.points}
          notes={keyed.shuffle_options ? [t`options shuffled for each student`] : []}
        />
      ) : null}
    </div>
  );
}

/** Code point of A, the letter of the first option shown. */
const LETTER_A = 0x41;

/** The letter of the option shown at `place` (0 is A). */
function letterAt(place: number): string {
  return String.fromCodePoint(LETTER_A + place);
}

/** The text or picture of a single-choice option, after the `letter` shown for it. */
function OptionContent({
  examId,
  option,
  letter,
}: {
  examId: number;
  option: ChoiceOption;
  letter: string;
}) {
  return (
    <>
      <strong className="font-semibold">{letter}</strong>
      {option.kind === "text" ? (
        <span>{option.text}</span>
      ) : (
        <img src={assetUrl(examId, option.asset_id)} alt={option.alt ?? ""} className={IMAGE} />
      )}
    </>
  );
}
