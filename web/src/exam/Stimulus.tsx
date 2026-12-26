import { Trans } from "@lingui/react/macro";
import type { ReactNode } from "react";
import { cn } from "cn";
import type { PoolOption, Stimulus } from "../api/generated/api.ts";
import { POOL_PICTURE, SIDE_POOL_PICTURE, assetUrl } from "./assets.ts";
import { type GapContext, GappedText } from "./GappedText.tsx";
import { Images } from "./items/parts.tsx";
import { Struck } from "./Struck.tsx";
import { ZoomImage } from "./ZoomImage.tsx";

/**
 * The classes of a picture in the pool beside the questions: on a phone's
 * bar its cell's width, at most `max-h-12` high (fitted inside, in its
 * own shape), `w-pool-side` in the column (two side by side).
 */
const SIDE_POOL_IMAGE =
  "block h-auto max-h-12 w-full object-contain rounded-md @3xl:max-h-none @3xl:w-pool-side";

/** The button around a picture of the pool beside the questions: its cell's width on a phone's bar. */
const SIDE_POOL_BUTTON = "w-full self-center @3xl:w-fit";

/** The pool beside the questions: a wrapping bar on a phone, a column in a wide frame. */
const SIDE_POOL = "flex flex-wrap gap-x-4 gap-y-2 @3xl:flex-col";

/**
 * A pool of pictures beside the questions: four in a row on a phone's bar
 * (eight pictures A–H in two rows, all in view), two columns in a wide
 * frame, so all of them fit the screen's height.
 */
const SIDE_PICTURE_POOL = "grid grid-cols-4 gap-x-2 gap-y-1 @3xl:grid-cols-2 @3xl:gap-3";

/** A pool with pictures above the questions: each picture above its word, as many in a row as fit. */
const PICTURE_POOL = "flex flex-wrap gap-4";

/** A pool of words above the questions: a list. */
const TEXT_POOL = "flex flex-col gap-2";

/**
 * The text of a passage, with its line breaks; with `gaps`, its numbered
 * gaps are answered in place. Marked `data-passage`: the runner measures
 * its paragraphs there (`runner/reading.ts`).
 */
function ExamText({ text, gaps }: { text: string; gaps: GapContext | undefined }) {
  return gaps ? (
    <GappedText text={text} context={gaps} />
  ) : (
    <p data-passage className="max-w-xl whitespace-pre-wrap">
      {text}
    </p>
  );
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

/** The size of a pool's own picture (its example) beside pictures: theirs; else the default. */
function examplePicture(options: PoolOption[], poolAside: boolean): string | undefined {
  if (!options.some((option) => option.image)) {
    return undefined;
  }
  return poolAside ? SIDE_POOL_PICTURE : POOL_PICTURE;
}

/** The classes of a pool's list: beside the questions or above them, with pictures or not. */
function poolClass(side: boolean, pictures: boolean): string {
  if (side) {
    return pictures ? SIDE_PICTURE_POOL : SIDE_POOL;
  }
  return pictures ? PICTURE_POOL : TEXT_POOL;
}

/**
 * The lettered options of a matching pool, each struck through once per
 * question that chose it (`uses`): a list, or, when the options have
 * pictures (a Young Learners word box), a grid with each picture above its
 * word. `side`: the pool beside the questions (a bar on a phone, a column
 * from a wide frame up).
 */
export function PoolOptions({
  examId,
  options,
  uses,
  side = false,
}: {
  examId: number;
  options: PoolOption[];
  uses: ReadonlyMap<string, number>;
  side?: boolean;
}) {
  const pictures = options.some((option) => option.image);
  return (
    <ul className={poolClass(side, pictures)}>
      {options.map((option) => (
        <li
          key={option.key}
          className={cn(pictures && "flex flex-col items-center justify-end gap-1 text-center")}
        >
          {option.image ? (
            // The word under it says what the picture shows.
            <ZoomImage
              src={assetUrl(examId, option.image)}
              className={side ? SIDE_POOL_IMAGE : POOL_PICTURE}
              buttonClassName={side ? SIDE_POOL_BUTTON : "self-center"}
            />
          ) : null}
          <Struck uses={uses.get(option.key) ?? 0}>
            <strong className="font-semibold">{option.key}</strong> {option.text}
          </Struck>
        </li>
      ))}
    </ul>
  );
}

/**
 * The text, recording, pictures or pool the section's items refer to.
 * `gaps` lets a gapped text be answered in place; `uses` strikes pool
 * options through as chosen; `poolAside` leaves the pool out (the section
 * shows it beside the questions).
 */
export function StimulusView({
  examId,
  stimulus,
  renderAudio,
  gaps,
  uses = new Map(),
  poolAside = false,
}: {
  examId: number;
  stimulus: Stimulus;
  renderAudio: ((src: string) => ReactNode) | undefined;
  gaps?: GapContext;
  uses?: ReadonlyMap<string, number>;
  poolAside?: boolean;
}) {
  switch (stimulus.kind) {
    case "passage_text":
    case "gapped_text":
      return (
        <div className="flex flex-col gap-3">
          <Images examId={examId} names={stimulus.images} />
          <ExamText
            text={stimulus.text}
            gaps={stimulus.kind === "gapped_text" ? gaps : undefined}
          />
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
          {/* Beside a pool of pictures (its example's), at their size. */}
          <Images
            examId={examId}
            names={stimulus.images}
            className={examplePicture(stimulus.options, poolAside)}
          />
          {stimulus.text ? <ExamText text={stimulus.text} gaps={gaps} /> : null}
          {poolAside ? null : (
            <PoolOptions examId={examId} options={stimulus.options} uses={uses} />
          )}
        </div>
      );
  }
}
