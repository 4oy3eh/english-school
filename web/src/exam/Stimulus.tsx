import { Trans } from "@lingui/react/macro";
import type { ReactNode } from "react";
import type { PoolOption, Stimulus } from "../api/generated/api.ts";
import { assetUrl } from "./assets.ts";
import { Images } from "./items/parts.tsx";

/** The classes of a picture in a pool of options: small, above its word. */
const POOL_IMAGE = "block max-h-32 max-w-full rounded-md";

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

/**
 * The lettered options of a matching pool: a list, or, when the options
 * have pictures (a Young Learners word box), a grid with each picture
 * above its word.
 */
function PoolOptions({ examId, options }: { examId: number; options: PoolOption[] }) {
  if (!options.some((option) => option.image)) {
    return (
      <ul className="flex flex-col gap-2">
        {options.map((option) => (
          <li key={option.key}>
            <strong className="font-semibold">{option.key}</strong> {option.text}
          </li>
        ))}
      </ul>
    );
  }
  return (
    <ul className="grid grid-cols-2 gap-4 sm:grid-cols-4">
      {options.map((option) => (
        <li key={option.key} className="flex flex-col items-center justify-end gap-1 text-center">
          {option.image ? (
            // The word under it says what the picture shows.
            <img src={assetUrl(examId, option.image)} alt="" className={POOL_IMAGE} />
          ) : null}
          <span>
            <strong className="font-semibold">{option.key}</strong> {option.text}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** The text, recording, pictures or pool the section's items refer to. */
export function StimulusView({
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
          {stimulus.audio ? (
            <AudioStimulus
              examId={examId}
              assetId={stimulus.audio.asset_id}
              previewAssetId={stimulus.audio.preview_asset_id}
              renderAudio={renderAudio}
            />
          ) : null}
          <Images examId={examId} names={stimulus.images} />
          {stimulus.text ? <ExamText text={stimulus.text} /> : null}
          <PoolOptions examId={examId} options={stimulus.options} />
        </div>
      );
  }
}
