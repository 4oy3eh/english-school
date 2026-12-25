import { useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import type { ChoiceOption } from "../../api/generated/api.ts";
import { IMAGE, assetUrl } from "../assets.ts";
import { ZoomButton } from "../ZoomImage.tsx";
import {
  CorrectMark,
  type FieldProps,
  QuestionImage,
  ItemMeta,
  type KeyedOf,
  type PublicOf,
} from "./parts.tsx";
import { letterAt } from "./letters.ts";

/**
 * A single-choice question: its prompt and picture, then one radio per
 * option in the order given. `keyed` (the question with its key) marks the key and adds the
 * marks and whether the options are shuffled for each student. With
 * `ownOrder` (a student's test, options maybe shuffled) the letters follow
 * the order shown, A first; otherwise each option shows its key, which a
 * class and its teacher name. Options that are letters only (the labels
 * of a picture, Movers Listening Parts 1 and 3) show those letters in
 * order, in one row. The answer is always the option's key.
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
  return (
    <div className="flex flex-col gap-2">
      <p id={promptId} className="whitespace-pre-wrap">
        {prompt}
      </p>
      {image ? <QuestionImage examId={examId} name={image} /> : null}
      <ChoiceOptions
        examId={examId}
        options={options}
        ownOrder={ownOrder}
        correct={keyed?.correct}
        field={{ name, value, onChange, disabled }}
        labelledBy={promptId}
      />
      {keyed ? (
        <ItemMeta
          points={keyed.points}
          notes={keyed.shuffle_options ? [t`options shuffled for each student`] : []}
        />
      ) : null}
    </div>
  );
}

/** The radios of a question's options, in a row when they are letters only. */
function ChoiceOptions({
  examId,
  options,
  ownOrder,
  correct,
  field,
  labelledBy,
}: {
  examId: number;
  options: ChoiceOption[];
  ownOrder: boolean;
  correct: string | undefined;
  field: Pick<FieldProps, "name" | "value" | "onChange" | "disabled">;
  labelledBy: string;
}) {
  const letters = lettersOnly(options);
  return (
    <RadioGroup
      name={field.name}
      // Letters only (a picture's labels, Movers Listening Part 1 and 3): one row, not a column.
      className={letters ? "flex flex-wrap gap-x-6 gap-y-2" : undefined}
      aria-labelledby={labelledBy}
      disabled={field.disabled}
      value={field.value}
      onValueChange={(chosen) => field.onChange(String(chosen))}
    >
      {shownOptions(options, letters, ownOrder).map(({ option, letter }) => (
        <OptionRow
          key={option.key}
          examId={examId}
          option={option}
          letter={letter}
          correct={option.key === correct}
        />
      ))}
    </RadioGroup>
  );
}

/**
 * The options in the order shown with the letter of each: letters only (a
 * picture's labels) are the answer themselves, so in their own order and
 * never relettered; in a student's own order the letters follow the order
 * shown; elsewhere each option shows its key.
 */
function shownOptions(options: ChoiceOption[], letters: boolean, ownOrder: boolean) {
  if (letters) {
    return [...options]
      .sort((first, second) => labelOf(first).localeCompare(labelOf(second)))
      .map((option) => ({ option, letter: labelOf(option) }));
  }
  return options.map((option, place) => ({
    option,
    letter: ownOrder ? letterAt(place) : option.key,
  }));
}

/**
 * The text of an option (a picture option's description); a letter option
 * printed without text ("") is called by its key, which is that letter.
 */
function labelOf(option: ChoiceOption): string {
  return option.kind === "text" ? option.text.trim() || option.key : (option.alt ?? "");
}

/** Whether every option is a letter or two (a picture's labels), no words or pictures. */
function lettersOnly(options: ChoiceOption[]): boolean {
  return options.every((option) => option.kind === "text" && option.text.trim().length <= 2);
}

/**
 * One option: its radio and its content in a label, the key's mark, and a
 * picture's enlarge button beside the label (a tap on the picture picks it).
 */
function OptionRow({
  examId,
  option,
  letter,
  correct,
}: {
  examId: number;
  option: ChoiceOption;
  letter: string;
  correct: boolean;
}) {
  return (
    <div className="flex items-start gap-2">
      <Label className="items-start leading-normal font-normal">
        <RadioGroupItem value={option.key} className="mt-1" />
        <span className="flex flex-wrap items-center gap-x-2">
          <OptionContent examId={examId} option={option} letter={letter} />
          {correct ? <CorrectMark /> : null}
        </span>
      </Label>
      {option.kind === "image" ? (
        <ZoomButton src={assetUrl(examId, option.asset_id)} alt={option.alt ?? ""} />
      ) : null}
    </div>
  );
}

/**
 * The text or picture of a single-choice option, after the `letter` shown
 * for it; a text that is the letter itself ("A") shows once.
 */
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
        option.text.trim() === "" || option.text === letter ? null : (
          <span>{option.text}</span>
        )
      ) : (
        <img src={assetUrl(examId, option.asset_id)} alt={option.alt ?? ""} className={IMAGE} />
      )}
    </>
  );
}
