import { Trans, useLingui } from "@lingui/react/macro";
import { CircleCheck } from "lucide-react";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  type ChoiceOption,
  type ExamItem,
  type Item,
  type PoolOption,
  type Section,
  type Stimulus,
  getGetAssetUrl,
} from "../api/generated/api.ts";

/** A single-choice question (one variant of the generated `Item`). */
type SingleChoice = Extract<Item, { item_type: "single_choice" }>;

/** URL of a picture or recording of exam `examId`. */
function assetUrl(examId: number, name: string): string {
  return getGetAssetUrl(examId, encodeURIComponent(name));
}

/** The classes of every picture in an exam. */
const IMAGE = "block max-h-80 max-w-full rounded-md";

/**
 * Answers held outside the section (the lesson room): the value shown for
 * each item and what to do when the user changes it. Without it, answers
 * typed in the section stay on the page (the teacher's preview).
 */
export interface Answering {
  /** The answer shown for an item ("" for none). */
  valueOf: (itemId: number) => string;
  /** The user changed the answer to an item. */
  onAnswer: (itemId: number, answer: string) => void;
  /** Whether the user may change answers now. */
  disabled: boolean;
}

/**
 * One section of an exam as a student sees it: the stimulus, then the
 * items. `showAnswers` adds the answer key (the teacher's preview, a checked
 * section in a lesson). `renderAudio` replaces the plain player of the
 * section's recording; `itemExtra` adds content under an item.
 */
export function ExamSection({
  examId,
  section,
  showAnswers,
  answering,
  renderAudio,
  itemExtra,
}: {
  examId: number;
  section: Section;
  showAnswers: boolean;
  answering?: Answering;
  renderAudio?: (src: string) => ReactNode;
  itemExtra?: (itemId: number) => ReactNode;
}) {
  const pool = section.stimulus.kind === "matching_pool" ? section.stimulus.options : [];
  return (
    <article className="flex min-w-0 flex-col gap-4">
      <h2 className="text-lg font-semibold">{section.title}</h2>
      <StimulusView examId={examId} stimulus={section.stimulus} renderAudio={renderAudio} />
      <ol className="flex list-decimal flex-col gap-4 pl-6">
        {section.items.map((each) => (
          <li key={each.id} className="pl-1">
            {/* A flex `li` would lose its number, so the column is inside. */}
            <div className="flex flex-col gap-2">
              <ItemView
                examId={examId}
                examItem={each}
                poolKeys={pool.map((option) => option.key)}
                showAnswers={showAnswers}
                answering={answering}
              />
              {itemExtra?.(each.id)}
            </div>
          </li>
        ))}
      </ol>
    </article>
  );
}

/** Pictures by asset id. */
function Images({ examId, names }: { examId: number; names: string[] | undefined }) {
  return (names ?? []).map((name) => (
    <img key={name} src={assetUrl(examId, name)} alt="" className={IMAGE} />
  ));
}

/** The text of a passage, with its line breaks. */
function ExamText({ text }: { text: string }) {
  return <p className="whitespace-pre-wrap">{text}</p>;
}

/** A section's recording, after the recorded instructions if there are any. */
function AudioStimulus({
  examId,
  assetId,
  previewAssetId,
  renderAudio,
}: {
  examId: number;
  assetId: string;
  previewAssetId: string | null | undefined;
  renderAudio: ((src: string) => ReactNode) | undefined;
}) {
  const src = assetUrl(examId, assetId);
  return (
    <>
      {previewAssetId ? (
        <div className="flex flex-col gap-1">
          <p className="text-muted-foreground">
            <Trans>Instructions</Trans>
          </p>
          {/* oxlint-disable-next-line jsx-a11y/media-has-caption -- a listening test: captions would give the answers away */}
          <audio
            controls
            preload="none"
            src={assetUrl(examId, previewAssetId)}
            className="w-full"
          />
        </div>
      ) : null}
      {renderAudio ? (
        renderAudio(src)
      ) : (
        // oxlint-disable-next-line jsx-a11y/media-has-caption -- a listening test: captions would give the answers away
        <audio controls preload="metadata" src={src} className="w-full" />
      )}
    </>
  );
}

/** The lettered options of a matching pool. */
function PoolOptions({ examId, options }: { examId: number; options: PoolOption[] }) {
  return (
    <ul className="flex flex-col gap-2">
      {options.map((option) => (
        <li key={option.key}>
          <strong className="font-semibold">{option.key}</strong> {option.text}
          {option.image ? <Images examId={examId} names={[option.image]} /> : null}
        </li>
      ))}
    </ul>
  );
}

/** The text, recording, pictures or pool the section's items refer to. */
function StimulusView({
  examId,
  stimulus,
  renderAudio,
}: {
  examId: number;
  stimulus: Stimulus;
  renderAudio: ((src: string) => ReactNode) | undefined;
}) {
  switch (stimulus.kind) {
    case "passage_text":
    case "gapped_text":
      return (
        <div className="flex flex-col gap-3">
          <Images examId={examId} names={stimulus.images} />
          <ExamText text={stimulus.text} />
        </div>
      );
    case "audio_asset":
      return (
        <div className="flex flex-col gap-3">
          <AudioStimulus
            examId={examId}
            assetId={stimulus.asset_id}
            previewAssetId={stimulus.preview_asset_id}
            renderAudio={renderAudio}
          />
          <Images examId={examId} names={stimulus.images} />
        </div>
      );
    case "image_set":
      return (
        <div className="flex flex-col gap-3">
          <Images examId={examId} names={stimulus.asset_ids} />
        </div>
      );
    case "matching_pool":
      return (
        <div className="flex flex-col gap-3">
          <Images examId={examId} names={stimulus.images} />
          {stimulus.text ? <ExamText text={stimulus.text} /> : null}
          <PoolOptions examId={examId} options={stimulus.options} />
        </div>
      );
  }
}

/** A question's prompt as the label of its field, and the answer key if given. */
function PromptedField({
  name,
  prompt,
  answer,
  children,
}: {
  name: string;
  prompt: string;
  answer: string | undefined;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={name} className="block leading-normal font-normal whitespace-pre-wrap">
        {prompt}
      </Label>
      {children}
      {answer === undefined ? null : <Answer text={answer} />}
    </div>
  );
}

/** What every answer field of an item gets: its name, value and handlers. */
interface FieldProps {
  /** The field's name and id (`item-<id>`). */
  name: string;
  /** The answer from outside (the lesson room); `undefined` keeps it on the page. */
  value: string | undefined;
  /** The user gave or changed the answer. */
  onChange: (answer: string) => void;
  /** Whether the user may change the answer now. */
  disabled: boolean;
}

/** One question with its input and, when asked, its answer key. */
function ItemView({
  examId,
  examItem,
  poolKeys,
  showAnswers,
  answering,
}: {
  examId: number;
  examItem: ExamItem;
  poolKeys: string[];
  showAnswers: boolean;
  answering: Answering | undefined;
}) {
  const { t } = useLingui();
  const { id, item } = examItem;
  const field: FieldProps = {
    name: `item-${id}`,
    value: answering?.valueOf(id),
    onChange: (answer) => answering?.onAnswer(id, answer),
    disabled: answering?.disabled ?? false,
  };
  switch (item.item_type) {
    case "single_choice": {
      const correct = showAnswers ? item.correct : undefined;
      return <ChoiceItem examId={examId} item={item} correct={correct} {...field} />;
    }
    case "gap_fill": {
      const key = gapAnswers(item.accepted, item.accepted_variants, t`also`);
      return (
        <PromptedField
          name={field.name}
          prompt={item.prompt}
          answer={showAnswers ? key : undefined}
        >
          <GapInput {...field} />
        </PromptedField>
      );
    }
    case "matching": {
      const key = showAnswers ? item.correct : undefined;
      return (
        <PromptedField name={field.name} prompt={item.prompt} answer={key}>
          <MatchSelect keys={poolKeys} {...field} />
        </PromptedField>
      );
    }
    case "unsupported":
      return <UnsupportedItem questionType={item.name} />;
  }
}

/** A question of a type this app cannot show yet, named by its type. */
function UnsupportedItem({ questionType }: { questionType: string }) {
  return (
    <p className="text-muted-foreground">
      <Trans>This question type ({questionType}) cannot be shown yet.</Trans>
    </p>
  );
}

/**
 * A single-choice question: its prompt and picture, then one radio per
 * option. Controlled when `value` comes from outside (the lesson room),
 * otherwise the choice stays on the page. `correct` marks the key.
 */
function ChoiceItem({
  examId,
  item,
  correct,
  name,
  value,
  onChange,
  disabled,
}: FieldProps & {
  examId: number;
  item: SingleChoice;
  correct: string | undefined;
}) {
  const { prompt, image, options } = item;
  const promptId = useId();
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
        {...(value === undefined ? {} : { value })}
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
    </div>
  );
}

/**
 * A matching question's choice of a pool key. Controlled when `value`
 * comes from outside (the lesson room), otherwise it stays on the page.
 */
function MatchSelect({ name, keys, value, onChange, disabled }: FieldProps & { keys: string[] }) {
  const items: Record<string, string> = { "": "–" };
  for (const key of keys) {
    items[key] = key;
  }
  return (
    <Select
      name={name}
      items={items}
      disabled={disabled}
      {...(value === undefined ? { defaultValue: "" } : { value })}
      onValueChange={(chosen) => onChange(chosen ?? "")}
    >
      <SelectTrigger id={name} className="w-24">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {Object.entries(items).map(([key, label]) => (
          <SelectItem key={key} value={key}>
            {label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/**
 * A gap's text field. With a `value` from outside, the typed text is sent
 * when the field loses focus or on Enter, and an outside change shows up
 * while the user is not typing.
 */
function GapInput({ name, value, onChange, disabled }: FieldProps) {
  const [draft, setDraft] = useState(value ?? "");
  const typing = useRef(false);
  useEffect(() => {
    if (value !== undefined && !typing.current) {
      setDraft(value);
    }
  }, [value]);
  const commit = () => {
    typing.current = false;
    if (value !== undefined && draft !== value) {
      onChange(draft);
    }
  };
  return (
    <Input
      id={name}
      type="text"
      name={name}
      autoComplete="off"
      spellCheck={false}
      disabled={disabled}
      value={draft}
      className="max-w-xs"
      onChange={(event) => {
        typing.current = true;
        setDraft(event.target.value);
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        }
      }}
    />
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

/** The accepted answers of a gap, with the accepted misspellings after `also`. */
function gapAnswers(accepted: string[], variants: string[] | undefined, also: string): string {
  const misspellings = variants?.length ? ` (${also}: ${variants.join(", ")})` : "";
  return accepted.join(" / ") + misspellings;
}

/** The mark of the correct option in the answer key: an icon and a word. */
function CorrectMark() {
  return (
    <span className="inline-flex items-center gap-1 font-medium">
      <CircleCheck aria-hidden className="size-4 text-success" />
      <Trans>correct</Trans>
    </span>
  );
}

/** An answer key under an item: an icon, the word "Answer" and the key. */
function Answer({ text }: { text: string }) {
  return (
    <p className="flex items-center gap-1">
      <CircleCheck aria-hidden className="size-4 shrink-0 text-success" />
      <span>
        <Trans>Answer:</Trans> <strong className="font-semibold">{text}</strong>
      </span>
    </p>
  );
}
