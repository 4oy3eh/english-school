import { Trans, useLingui } from "@lingui/react/macro";
import { ImagePlus, Plus, X } from "lucide-react";
import type { ReactNode } from "react";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import type { ChoiceOption, Item } from "../api/generated/api.ts";
import { AssetField } from "./AssetField.tsx";
import { CheckField, NumberField, TextAreaField, TextList } from "./fields.tsx";
import {
  ColourForm,
  DrawingKey,
  type FormProps,
  KwtForm,
  MarkRowForm,
  WritingForm,
} from "./TaskFields.tsx";
import { nextKey, pictureOption, replaced, textOption, without } from "./templates.ts";

/** Props of the fields of any question. */
interface ItemFieldsProps {
  /** The exam the files belong to. */
  examId: number;
  /** Start of the fields' ids. */
  id: string;
  /** The question as typed. */
  item: Item;
  /** The letters of the section's matching pool. */
  poolKeys: string[];
  /** Called with the changed question. */
  onChange: (item: Item) => void;
}

/**
 * The fields of a question: its text, its type's own fields with the
 * answer key, and its marks (a row to mark always earns one).
 */
export function ItemFields({ examId, id, item, poolKeys, onChange }: ItemFieldsProps) {
  return (
    <>
      <TextAreaField
        id={`${id}-prompt`}
        label={<PromptLabel type={item.item_type} />}
        value={item.prompt}
        onChange={(prompt) => onChange({ ...item, prompt })}
      />
      <TypeFields examId={examId} id={id} item={item} poolKeys={poolKeys} onChange={onChange} />
      {item.item_type === "mark_toggle" ? null : (
        <NumberField
          id={`${id}-points`}
          label={<Trans>Marks</Trans>}
          min={1}
          max={20}
          value={item.points}
          onChange={(points) => onChange({ ...item, points: points ?? 1 })}
        />
      )}
    </>
  );
}

/** What the prompt of a question of `type` is called. */
function PromptLabel({ type }: { type: Item["item_type"] }): ReactNode {
  switch (type) {
    case "key_word_transformation":
      return <Trans>Sentence to transform</Trans>;
    case "open_writing":
    case "colour_task":
    case "drawing":
      return <Trans>Task</Trans>;
    case "mark_toggle":
      return <Trans>Row</Trans>;
    default:
      return <Trans>Question</Trans>;
  }
}

/** The fields of the item's type. */
function TypeFields({ examId, id, item, poolKeys, onChange }: ItemFieldsProps) {
  const { t } = useLingui();
  const props = { examId, id, onChange };
  switch (item.item_type) {
    case "single_choice":
      return <ChoiceForm {...props} item={item} />;
    case "gap_fill":
      return <GapForm {...props} item={item} />;
    case "matching":
      return (
        <SelectField
          id={`${id}-correct`}
          label={<Trans>Correct option</Trans>}
          items={letters(poolKeys, item.correct, t`Not chosen`)}
          value={item.correct}
          onPick={(correct) => onChange({ ...item, correct })}
        />
      );
    case "key_word_transformation":
      return <KwtForm {...props} item={item} />;
    case "open_writing":
      return <WritingForm {...props} item={item} />;
    case "colour_task":
      return <ColourForm {...props} item={item} />;
    case "mark_toggle":
      return <MarkRowForm {...props} item={item} />;
    case "drawing":
      return <DrawingKey item={item} />;
  }
}

/**
 * The letters to choose the key from, plus the stored one if it is gone;
 * an empty key shows as `none`.
 */
function letters(keys: readonly string[], correct: string, none: string): Record<string, string> {
  const items = Object.fromEntries(keys.map((key) => [key, key]));
  if (!keys.includes(correct)) {
    items[correct] = correct === "" ? none : correct;
  }
  return items;
}

/** A single choice: its picture, the options and which one is right. */
function ChoiceForm({ examId, id, item, onChange }: FormProps<"single_choice">) {
  const { t } = useLingui();
  const keys = item.options.map((option) => option.key);
  return (
    <>
      <AssetField
        examId={examId}
        id={`${id}-image`}
        label={<Trans>Picture with the question</Trans>}
        kind="picture"
        optional
        value={item.image}
        onChange={(image) => onChange({ ...item, image })}
      />
      <ChoiceOptions
        examId={examId}
        id={`${id}-options`}
        options={item.options}
        onChange={(options) => onChange({ ...item, options })}
      />
      <SelectField
        id={`${id}-correct`}
        label={<Trans>Correct option</Trans>}
        items={letters(keys, item.correct, t`Not chosen`)}
        value={item.correct}
        onPick={(correct) => onChange({ ...item, correct })}
      />
      <CheckField
        id={`${id}-shuffle`}
        label={<Trans>Shuffle the options for each student</Trans>}
        checked={item.shuffle_options}
        onChange={(shuffle_options) => onChange({ ...item, shuffle_options })}
      />
    </>
  );
}

/** One option of a single choice: a text, or a picture with its description. */
function ChoiceOptionFields({
  examId,
  id,
  option,
  onChange,
}: {
  examId: number;
  id: string;
  option: ChoiceOption;
  onChange: (option: ChoiceOption) => void;
}) {
  const key = option.key;
  if (option.kind === "text") {
    return (
      <TextField
        id={id}
        label={<Trans>Option {key}</Trans>}
        className="min-w-48 flex-1"
        value={option.text}
        onChange={(event) => onChange({ ...option, text: event.target.value })}
      />
    );
  }
  return (
    <>
      <AssetField
        examId={examId}
        id={id}
        label={<Trans>Picture of option {key}</Trans>}
        kind="picture"
        value={option.asset_id}
        onChange={(name) => onChange({ ...option, asset_id: name ?? "" })}
      />
      <TextField
        id={`${id}-alt`}
        label={<Trans>What picture {key} shows (for screen readers)</Trans>}
        className="min-w-48 flex-1"
        value={option.alt ?? ""}
        onChange={(event) => onChange({ ...option, alt: event.target.value || null })}
      />
    </>
  );
}

/** The options of a single choice, each removable, and buttons to add one. */
function ChoiceOptions({
  examId,
  id,
  options,
  onChange,
}: {
  examId: number;
  id: string;
  options: ChoiceOption[];
  onChange: (options: ChoiceOption[]) => void;
}) {
  const { t } = useLingui();
  const next = nextKey(options);
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Options</Trans>
      </legend>
      {options.map((option, index) => {
        const key = option.key;
        return (
          <div key={key} className="flex flex-wrap items-end gap-3">
            <ChoiceOptionFields
              examId={examId}
              id={`${id}-${key}`}
              option={option}
              onChange={(changed) => onChange(replaced(options, index, changed))}
            />
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label={t`Remove option ${key}`}
              onClick={() => onChange(without(options, index))}
            >
              <X aria-hidden />
            </Button>
          </div>
        );
      })}
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          onClick={() => onChange([...options, textOption(next)])}
        >
          <Plus aria-hidden />
          <Trans>Add a text option</Trans>
        </Button>
        <Button
          type="button"
          variant="outline"
          onClick={() => onChange([...options, pictureOption(next)])}
        >
          <ImagePlus aria-hidden />
          <Trans>Add a picture option</Trans>
        </Button>
      </div>
    </fieldset>
  );
}

/** A gap: the answers it accepts, fully or in part, and how it is typed. */
function GapForm({ examId, id, item, onChange }: FormProps<"gap_fill">) {
  const { t } = useLingui();
  return (
    <>
      <AssetField
        examId={examId}
        id={`${id}-image`}
        label={<Trans>Picture with the gap</Trans>}
        kind="picture"
        optional
        value={item.image}
        onChange={(image) => onChange({ ...item, image })}
      />
      <TextList
        id={`${id}-accepted`}
        label={<Trans>Correct answers</Trans>}
        values={item.accepted}
        onChange={(accepted) => onChange({ ...item, accepted })}
        entryLabel={(number) => t`Correct answer ${number}`}
        addLabel={<Trans>Add an answer</Trans>}
      />
      <TextList
        id={`${id}-variants`}
        label={<Trans>Misspellings also accepted</Trans>}
        values={item.accepted_variants}
        onChange={(accepted_variants) => onChange({ ...item, accepted_variants })}
        entryLabel={(number) => t`Misspelling ${number}`}
        addLabel={<Trans>Add a misspelling</Trans>}
      />
      <TextList
        id={`${id}-partial`}
        label={<Trans>Answers worth part of the marks</Trans>}
        values={item.partial}
        onChange={(partial) => onChange({ ...item, partial })}
        entryLabel={(number) => t`Partial answer ${number}`}
        addLabel={<Trans>Add a partial answer</Trans>}
      />
      <TextList
        id={`${id}-rejected`}
        label={<Trans>Answers marked wrong</Trans>}
        values={item.rejected}
        onChange={(rejected) => onChange({ ...item, rejected })}
        entryLabel={(number) => t`Wrong answer ${number}`}
        addLabel={<Trans>Add a wrong answer</Trans>}
      />
      <CheckField
        id={`${id}-review`}
        label={<Trans>The teacher checks answers that are not listed</Trans>}
        checked={item.review_unmatched}
        onChange={(review_unmatched) => onChange({ ...item, review_unmatched })}
      />
      <GapLimits id={id} item={item} onChange={onChange} />
    </>
  );
}

/** The word a gap's answer is formed from, its word limit and number keyboard. */
function GapLimits({ id, item, onChange }: Omit<FormProps<"gap_fill">, "examId">) {
  return (
    <div className="flex flex-wrap items-end gap-3">
      <TextField
        id={`${id}-stem`}
        label={<Trans>Word to form the answer from</Trans>}
        className="min-w-48"
        value={item.stem_word ?? ""}
        onChange={(event) => onChange({ ...item, stem_word: event.target.value || null })}
      />
      <NumberField
        id={`${id}-max-words`}
        label={<Trans>Most words</Trans>}
        optional
        min={1}
        max={20}
        value={item.max_words}
        onChange={(max_words) => onChange({ ...item, max_words })}
      />
      <CheckField
        id={`${id}-numeric`}
        label={<Trans>The answer is a number</Trans>}
        checked={item.numeric}
        onChange={(numeric) => onChange({ ...item, numeric })}
      />
    </div>
  );
}
