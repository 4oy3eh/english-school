import { Trans, useLingui } from "@lingui/react/macro";
import { Plus, X } from "lucide-react";
import { SelectField } from "@/components/SelectField";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import { GradeMode, type Item, type KwtAnswer } from "../api/generated/api.ts";
import { AssetField } from "./AssetField.tsx";
import { CheckField, NumberField, TextAreaField, TextList } from "./fields.tsx";
import { type ItemOf, isColour, replaced, without } from "./templates.ts";

/** Props of the form of one item type. */
export interface FormProps<T extends Item["item_type"]> {
  /** The exam the files belong to. */
  examId: number;
  /** Start of the fields' ids. */
  id: string;
  /** The item as typed. */
  item: ItemOf<T>;
  /** Called with the changed item. */
  onChange: (item: ItemOf<T>) => void;
}

/**
 * A key word transformation: the key word, the second sentence with its
 * gap, the accepted answers in two halves, and the word limits.
 */
export function KwtForm({ id, item, onChange }: FormProps<"key_word_transformation">) {
  return (
    <>
      <TextField
        id={`${id}-key-word`}
        label={<Trans>Key word</Trans>}
        className="max-w-60"
        value={item.key_word}
        onChange={(event) => onChange({ ...item, key_word: event.target.value })}
      />
      <div className="flex flex-col gap-1">
        <TextField
          id={`${id}-gapped`}
          label={<Trans>Second sentence with the gap</Trans>}
          aria-describedby={`${id}-gapped-hint`}
          value={item.gapped_sentence}
          onChange={(event) => onChange({ ...item, gapped_sentence: event.target.value })}
        />
        <p id={`${id}-gapped-hint`} className="text-sm text-muted-foreground">
          <Trans>Mark the one gap with four underscores: ____</Trans>
        </p>
      </div>
      <KwtAnswers
        id={`${id}-answers`}
        answers={item.answers}
        onChange={(answers) => onChange({ ...item, answers })}
      />
      <KwtLimits id={id} item={item} onChange={onChange} />
    </>
  );
}

/** The accepted answers of a key word transformation, each in two halves. */
function KwtAnswers({
  id,
  answers,
  onChange,
}: {
  id: string;
  answers: KwtAnswer[];
  onChange: (answers: KwtAnswer[]) => void;
}) {
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Correct answers (each half earns a mark)</Trans>
      </legend>
      {answers.map((answer, index) => (
        <KwtAnswerFields
          // Answers have no id of their own: the position is their key.
          key={index}
          id={`${id}-${index + 1}`}
          number={index + 1}
          answer={answer}
          onChange={(changed) => onChange(replaced(answers, index, changed))}
          onRemove={() => onChange(without(answers, index))}
        />
      ))}
      <div>
        <Button
          type="button"
          variant="outline"
          onClick={() => onChange([...answers, { part_a: [""], part_b: [""] }])}
        >
          <Plus aria-hidden />
          <Trans>Add an answer</Trans>
        </Button>
      </div>
    </fieldset>
  );
}

/** Answer `number` of a key word transformation: its two halves' variants. */
function KwtAnswerFields({
  id,
  number,
  answer,
  onChange,
  onRemove,
}: {
  id: string;
  number: number;
  answer: KwtAnswer;
  onChange: (answer: KwtAnswer) => void;
  onRemove: () => void;
}) {
  const { t } = useLingui();
  return (
    <div className="flex flex-wrap items-start gap-3 rounded-md border p-3">
      <TextList
        id={`${id}-a`}
        label={<Trans>Answer {number}: first half</Trans>}
        values={answer.part_a}
        onChange={(part_a) => onChange({ ...answer, part_a })}
        entryLabel={(entry) => t`Answer ${number}, first half ${entry}`}
        addLabel={<Trans>Add a variant</Trans>}
      />
      <TextList
        id={`${id}-b`}
        label={<Trans>Answer {number}: second half</Trans>}
        values={answer.part_b}
        onChange={(part_b) => onChange({ ...answer, part_b })}
        entryLabel={(entry) => t`Answer ${number}, second half ${entry}`}
        addLabel={<Trans>Add a variant</Trans>}
      />
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="ml-auto"
        aria-label={t`Remove answer ${number}`}
        onClick={onRemove}
      >
        <X aria-hidden />
      </Button>
    </div>
  );
}

/**
 * The word limits of a key word transformation; left empty (stored as 0),
 * the exam's level gives them.
 */
function KwtLimits({ id, item, onChange }: Omit<FormProps<"key_word_transformation">, "examId">) {
  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-end gap-3">
        <NumberField
          id={`${id}-min-words`}
          label={<Trans>Fewest words</Trans>}
          optional
          min={1}
          max={12}
          value={item.min_words || null}
          onChange={(min_words) => onChange({ ...item, min_words: min_words ?? 0 })}
        />
        <NumberField
          id={`${id}-max-words`}
          label={<Trans>Most words</Trans>}
          optional
          min={1}
          max={12}
          value={item.max_words || null}
          onChange={(max_words) => onChange({ ...item, max_words: max_words ?? 0 })}
        />
      </div>
      <p className="text-sm text-muted-foreground">
        <Trans>The key word counts. Left empty, the limits of the exam's level apply.</Trans>
      </p>
    </div>
  );
}

/** A writing task: what to cover, the length, who marks it and how. */
export function WritingForm({ id, item, onChange }: FormProps<"open_writing">) {
  const { t } = useLingui();
  return (
    <>
      <TextList
        id={`${id}-bullets`}
        label={<Trans>What the text must cover</Trans>}
        values={item.bullet_points}
        onChange={(bullet_points) => onChange({ ...item, bullet_points })}
        entryLabel={(number) => t`Point ${number}`}
        addLabel={<Trans>Add a point</Trans>}
      />
      <NumberField
        id={`${id}-word-min`}
        label={<Trans>Fewest words</Trans>}
        min={1}
        max={1000}
        value={item.word_min || null}
        onChange={(word_min) => onChange({ ...item, word_min: word_min ?? 0 })}
      />
      <SelectField
        id={`${id}-grade-mode`}
        label={<Trans>Who marks it</Trans>}
        items={{ manual: t`The teacher`, llm: t`AI, checked by the teacher` }}
        value={item.grade_mode}
        onPick={(mode) =>
          onChange({
            ...item,
            grade_mode: mode === GradeMode.llm ? GradeMode.llm : GradeMode.manual,
          })
        }
      />
      <CheckField
        id={`${id}-optional`}
        label={<Trans>One of the tasks to choose from: left blank, it is not marked</Trans>}
        checked={item.optional}
        onChange={(optional) => onChange({ ...item, optional })}
      />
      <TextAreaField
        id={`${id}-rubric`}
        label={<Trans>How to mark it (students do not see this)</Trans>}
        value={item.rubric}
        onChange={(rubric) => onChange({ ...item, rubric })}
      />
    </>
  );
}

/** A colouring task: the picture, the colours offered and what goes where. */
export function ColourForm({ examId, id, item, onChange }: FormProps<"colour_task">) {
  const { t } = useLingui();
  return (
    <>
      <AssetField
        examId={examId}
        id={`${id}-picture`}
        label={<Trans>Picture to colour</Trans>}
        kind="picture"
        value={item.asset_id}
        onChange={(name) => onChange({ ...item, asset_id: name ?? "" })}
      />
      <div className="flex flex-col gap-1">
        <TextList
          id={`${id}-palette`}
          label={<Trans>Colours</Trans>}
          values={item.palette}
          onChange={(palette) => onChange({ ...item, palette })}
          entryLabel={(number) => t`Colour ${number}`}
          addLabel={<Trans>Add a colour</Trans>}
          before={(colour) => <Swatch colour={colour} />}
        />
        <p className="text-sm text-muted-foreground">
          <Trans>An English colour name, such as red, or a code, such as #ff8800.</Trans>
        </p>
      </div>
      <TextAreaField
        id={`${id}-key`}
        label={<Trans>What to colour how (for the teacher)</Trans>}
        value={item.key}
        onChange={(key) => onChange({ ...item, key })}
      />
    </>
  );
}

/** A square of `colour`; empty when it is not a colour yet. */
function Swatch({ colour }: { colour: string }) {
  return (
    <span
      aria-hidden
      className="size-9 shrink-0 rounded-md border"
      style={isColour(colour) ? { background: colour } : undefined}
    />
  );
}

/** A row to mark: its picture and whether it should be marked. */
export function MarkRowForm({ examId, id, item, onChange }: FormProps<"mark_toggle">) {
  return (
    <>
      <AssetField
        examId={examId}
        id={`${id}-image`}
        label={<Trans>Picture of the row</Trans>}
        kind="picture"
        optional
        value={item.image}
        onChange={(image) => onChange({ ...item, image })}
      />
      <CheckField
        id={`${id}-correct`}
        label={<Trans>This row should be marked</Trans>}
        checked={item.correct}
        onChange={(correct) => onChange({ ...item, correct })}
      />
    </>
  );
}

/**
 * A drawing's picture and answer key, shown but not edited: the key's
 * zones lie on the picture, so both change only by export and import.
 */
export function DrawingKey({ item }: { item: ItemOf<"drawing"> }) {
  const picture = item.asset_id;
  const target = item.target;
  const zones = target.mode === "region" ? target.zones.length : 0;
  const lines = target.mode === "lines" ? target.segments.length : 0;
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
        <dt className="text-muted-foreground">
          <Trans>Picture</Trans>
        </dt>
        <dd>{picture}</dd>
        <dt className="text-muted-foreground">
          <Trans>Answer key</Trans>
        </dt>
        <dd>
          {target.mode === "region" ? (
            <Trans>Zones to draw in: {zones}</Trans>
          ) : (
            <Trans>Lines to draw: {lines}</Trans>
          )}
        </dd>
      </dl>
      <p className="text-sm text-muted-foreground">
        <Trans>The picture and the answer key change by exporting the exam and importing it.</Trans>
      </p>
    </div>
  );
}
