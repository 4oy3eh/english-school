import { type ReactNode, useEffect, useRef, useState } from "react";
import {
  type ChoiceOption,
  type ExamItem,
  type Section,
  type Stimulus,
  getGetAssetUrl,
} from "../api/generated/api.ts";

/** URL of a picture or recording of exam `examId`. */
function assetUrl(examId: number, name: string): string {
  return getGetAssetUrl(examId, encodeURIComponent(name));
}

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
    <article>
      <h3>{section.title}</h3>
      <StimulusView examId={examId} stimulus={section.stimulus} renderAudio={renderAudio} />
      <ol>
        {section.items.map((each) => (
          <li key={each.id}>
            <ItemView
              examId={examId}
              examItem={each}
              poolKeys={pool.map((option) => option.key)}
              showAnswers={showAnswers}
              answering={answering}
            />
            {itemExtra?.(each.id)}
          </li>
        ))}
      </ol>
    </article>
  );
}

/** Pictures by asset id. */
function Images({ examId, names }: { examId: number; names: string[] | undefined }) {
  return (names ?? []).map((name) => (
    <img key={name} src={assetUrl(examId, name)} alt="" className="exam-image" />
  ));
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
        <div>
          <Images examId={examId} names={stimulus.images} />
          <p className="exam-text">{stimulus.text}</p>
        </div>
      );
    case "audio_asset": {
      const src = assetUrl(examId, stimulus.asset_id);
      return (
        <div>
          {stimulus.preview_asset_id ? (
            <p>
              Instructions:{" "}
              <audio controls preload="none" src={assetUrl(examId, stimulus.preview_asset_id)} />
            </p>
          ) : null}
          {renderAudio ? renderAudio(src) : <audio controls preload="metadata" src={src} />}
          <Images examId={examId} names={stimulus.images} />
        </div>
      );
    }
    case "image_set":
      return (
        <div>
          <Images examId={examId} names={stimulus.asset_ids} />
        </div>
      );
    case "matching_pool":
      return (
        <div>
          <Images examId={examId} names={stimulus.images} />
          {stimulus.text ? <p className="exam-text">{stimulus.text}</p> : null}
          <ul>
            {stimulus.options.map((option) => (
              <li key={option.key}>
                <strong>{option.key}</strong> {option.text}
                {option.image ? <Images examId={examId} names={[option.image]} /> : null}
              </li>
            ))}
          </ul>
        </div>
      );
  }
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
  const { id, item } = examItem;
  const name = `item-${id}`;
  const value = answering?.valueOf(id);
  const change = (answer: string) => answering?.onAnswer(id, answer);
  const disabled = answering?.disabled ?? false;
  switch (item.item_type) {
    case "single_choice":
      return (
        <fieldset disabled={disabled}>
          <legend className="exam-text">{item.prompt}</legend>
          {item.image ? <Images examId={examId} names={[item.image]} /> : null}
          {item.options.map((option) => (
            <label key={option.key} className="exam-option">
              <input
                type="radio"
                name={name}
                value={option.key}
                checked={value === undefined ? undefined : value === option.key}
                onChange={() => change(option.key)}
              />
              <OptionContent examId={examId} option={option} />
              {showAnswers && option.key === item.correct ? <Answer text="correct" /> : null}
            </label>
          ))}
        </fieldset>
      );
    case "gap_fill":
      return (
        <label>
          <span className="exam-text">{item.prompt}</span>{" "}
          <GapInput name={name} value={value} onCommit={change} disabled={disabled} />
          {showAnswers ? <Answer text={gapAnswers(item.accepted, item.accepted_variants)} /> : null}
        </label>
      );
    case "matching":
      return (
        <label>
          <span className="exam-text">{item.prompt}</span>{" "}
          <select
            name={name}
            disabled={disabled}
            {...(value === undefined ? { defaultValue: "" } : { value })}
            onChange={(event) => change(event.target.value)}
          >
            <option value="">–</option>
            {poolKeys.map((key) => (
              <option key={key} value={key}>
                {key}
              </option>
            ))}
          </select>
          {showAnswers ? <Answer text={item.correct} /> : null}
        </label>
      );
    case "unsupported":
      return <p>This question type ({item.name}) cannot be shown yet.</p>;
  }
}

/**
 * A gap's text field. With a `value` from outside, the typed text is sent
 * when the field loses focus or on Enter, and an outside change shows up
 * while the user is not typing.
 */
function GapInput({
  name,
  value,
  onCommit,
  disabled,
}: {
  name: string;
  value: string | undefined;
  onCommit: (answer: string) => void;
  disabled: boolean;
}) {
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
      onCommit(draft);
    }
  };
  return (
    <input
      type="text"
      name={name}
      autoComplete="off"
      spellCheck={false}
      disabled={disabled}
      value={draft}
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
      <strong>{option.key}</strong>{" "}
      {option.kind === "text" ? (
        option.text
      ) : (
        <img
          src={assetUrl(examId, option.asset_id)}
          alt={option.alt ?? ""}
          className="exam-image"
        />
      )}
    </>
  );
}

/** The accepted answers of a gap, with the accepted misspellings. */
function gapAnswers(accepted: string[], variants: string[] | undefined): string {
  const also = variants?.length ? ` (also: ${variants.join(", ")})` : "";
  return accepted.join(" / ") + also;
}

/** An answer key next to an item. */
function Answer({ text }: { text: string }) {
  return <span className="exam-answer"> ✓ {text}</span>;
}
