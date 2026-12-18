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
 * One section of an exam as a student sees it: the stimulus, then the
 * items. With `showAnswers` (the teacher's preview) every item also shows
 * its answer key. Answers typed here stay on the page.
 */
export function ExamSection({
  examId,
  section,
  showAnswers,
}: {
  examId: number;
  section: Section;
  showAnswers: boolean;
}) {
  const pool = section.stimulus.kind === "matching_pool" ? section.stimulus.options : [];
  return (
    <article>
      <h3>{section.title}</h3>
      <StimulusView examId={examId} stimulus={section.stimulus} />
      <ol>
        {section.items.map((each) => (
          <li key={each.id}>
            <ItemView
              examId={examId}
              examItem={each}
              poolKeys={pool.map((option) => option.key)}
              showAnswers={showAnswers}
            />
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
function StimulusView({ examId, stimulus }: { examId: number; stimulus: Stimulus }) {
  switch (stimulus.kind) {
    case "passage_text":
    case "gapped_text":
      return (
        <div>
          <Images examId={examId} names={stimulus.images} />
          <p className="exam-text">{stimulus.text}</p>
        </div>
      );
    case "audio_asset":
      return (
        <div>
          {stimulus.preview_asset_id ? (
            <p>
              Instructions:{" "}
              <audio controls preload="none" src={assetUrl(examId, stimulus.preview_asset_id)} />
            </p>
          ) : null}
          <audio controls preload="metadata" src={assetUrl(examId, stimulus.asset_id)} />
          <Images examId={examId} names={stimulus.images} />
        </div>
      );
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

/** One question with its input and, in the preview, its answer key. */
function ItemView({
  examId,
  examItem,
  poolKeys,
  showAnswers,
}: {
  examId: number;
  examItem: ExamItem;
  poolKeys: string[];
  showAnswers: boolean;
}) {
  const { id, item } = examItem;
  const name = `item-${id}`;
  switch (item.item_type) {
    case "single_choice":
      return (
        <fieldset>
          <legend className="exam-text">{item.prompt}</legend>
          {item.image ? <Images examId={examId} names={[item.image]} /> : null}
          {item.options.map((option) => (
            <label key={option.key} className="exam-option">
              <input type="radio" name={name} value={option.key} />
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
          <input type="text" name={name} autoComplete="off" spellCheck={false} />
          {showAnswers ? <Answer text={gapAnswers(item.accepted, item.accepted_variants)} /> : null}
        </label>
      );
    case "matching":
      return (
        <label>
          <span className="exam-text">{item.prompt}</span>{" "}
          <select name={name} defaultValue="">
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

/** An answer key in the teacher's preview. */
function Answer({ text }: { text: string }) {
  return <span className="exam-answer"> ✓ {text}</span>;
}
