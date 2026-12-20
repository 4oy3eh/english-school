import { useLingui } from "@lingui/react/macro";
import { useId } from "react";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import type { ChoiceOption, Item } from "../../api/generated/api.ts";
import { IMAGE, assetUrl } from "../assets.ts";
import { CorrectMark, type FieldProps, Images, ItemMeta } from "./parts.tsx";

/** A single-choice question (one variant of the generated `Item`). */
type SingleChoice = Extract<Item, { item_type: "single_choice" }>;

/**
 * A single-choice question: its prompt and picture, then one radio per
 * option in the printed order. `showAnswers` marks the key and adds the
 * marks and whether the options are shuffled for each student.
 */
export function ChoiceItem({
  examId,
  item,
  showAnswers,
  name,
  value,
  onChange,
  disabled,
}: FieldProps & { examId: number; item: SingleChoice; showAnswers: boolean }) {
  const { t } = useLingui();
  const { prompt, image, options } = item;
  const promptId = useId();
  const correct = showAnswers ? item.correct : undefined;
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
        {options.map((option) => (
          <Label key={option.key} className="items-start leading-normal font-normal">
            <RadioGroupItem value={option.key} className="mt-1" />
            <span className="flex flex-wrap items-center gap-x-2">
              <OptionContent examId={examId} option={option} />
              {option.key === correct ? <CorrectMark /> : null}
            </span>
          </Label>
        ))}
      </RadioGroup>
      {showAnswers ? (
        <ItemMeta
          points={item.points}
          notes={item.shuffle_options ? [t`options shuffled for each student`] : []}
        />
      ) : null}
    </div>
  );
}

/** The text or picture of a single-choice option, after its letter. */
function OptionContent({ examId, option }: { examId: number; option: ChoiceOption }) {
  return (
    <>
      <strong className="font-semibold">{option.key}</strong>
      {option.kind === "text" ? (
        <span>{option.text}</span>
      ) : (
        <img src={assetUrl(examId, option.asset_id)} alt={option.alt ?? ""} className={IMAGE} />
      )}
    </>
  );
}
