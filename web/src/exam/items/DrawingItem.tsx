import { useLingui } from "@lingui/react/macro";
import { cn } from "cn";
import type { DrawingTarget, Item, Zone } from "../../api/generated/api.ts";
import { IMAGE, assetUrl } from "../assets.ts";
import { Answer, type FieldProps, Images, ItemMeta, NotInLesson } from "./parts.tsx";
import { PictureAnswer } from "./PictureAnswer.tsx";
import { PictureStage } from "./PictureStage.tsx";

/** A drawing (one variant of the generated `Item`). */
type Drawing = Extract<Item, { item_type: "drawing" }>;

/** Lines of the answer key: 3 px however the picture is scaled. */
const KEY_LINE = "stroke-primary stroke-3 [vector-effect:non-scaling-stroke]";

/**
 * A drawing of the reasoning tests: the task, then the picture, which opens
 * the drawing window with a pen. Without `takesAnswer` (a lesson) only the
 * picture and why it takes no answer. `showAnswers` adds the key drawn on
 * the picture, the marks and who marks it.
 */
export function DrawingItem({
  examId,
  item,
  showAnswers,
  takesAnswer,
  ...field
}: FieldProps & { examId: number; item: Drawing; showAnswers: boolean; takesAnswer: boolean }) {
  const { t } = useLingui();
  return (
    <div className="flex flex-col gap-2">
      <p className="whitespace-pre-wrap">{item.prompt}</p>
      {takesAnswer ? (
        <PictureAnswer examId={examId} assetId={item.asset_id} prompt={item.prompt} {...field} />
      ) : (
        <>
          <Images examId={examId} names={[item.asset_id]} />
          <NotInLesson />
        </>
      )}
      {showAnswers ? (
        <>
          <Answer
            text={item.target.mode === "region" ? t`ink in the marked areas` : t`the lines shown`}
          />
          <PictureStage
            src={assetUrl(examId, item.asset_id)}
            picture={undefined}
            imageClassName={IMAGE}
          >
            <TargetLayer target={item.target} />
          </PictureStage>
          <ItemMeta points={item.points} notes={[t`marked by the teacher`]} />
        </>
      ) : null}
    </div>
  );
}

/** A zone of the key: dashed and lightly filled. */
function ZoneShape({ zone }: { zone: Zone }) {
  const look = { className: cn(KEY_LINE, "fill-primary/20"), strokeDasharray: "6 4" };
  return zone.kind === "rect" ? (
    <rect x={zone.x} y={zone.y} width={zone.w} height={zone.h} {...look} />
  ) : (
    <polygon points={zone.points.map((point) => point.join(",")).join(" ")} {...look} />
  );
}

/** The answer key over the picture, in its fractions: the zones, or the square and its lines. */
function TargetLayer({ target }: { target: DrawingTarget }) {
  const { t } = useLingui();
  const shapes =
    target.mode === "region" ? (
      // oxlint-disable-next-line react/no-array-index-key -- zones have no id and never move
      target.zones.map((zone, index) => <ZoneShape key={index} zone={zone} />)
    ) : (
      <SquareLines target={target} />
    );
  return (
    <svg
      role="img"
      aria-label={t`The answer drawn on the picture`}
      viewBox="0 0 1 1"
      preserveAspectRatio="none"
      className="absolute inset-0 size-full"
    >
      {shapes}
    </svg>
  );
}

/** The square of a "divide the square" key, dashed, with its lines in it. */
function SquareLines({ target }: { target: Extract<DrawingTarget, { mode: "lines" }> }) {
  const { square } = target;
  const at = (point: number[]) => ({
    x: square.x + (point[0] ?? 0) * square.w,
    y: square.y + (point[1] ?? 0) * square.h,
  });
  return (
    <>
      <rect
        x={square.x}
        y={square.y}
        width={square.w}
        height={square.h}
        fill="none"
        className={KEY_LINE}
        strokeDasharray="6 4"
      />
      {target.segments.map((segment) => {
        const [start, end] = [at(segment.a), at(segment.b)];
        return (
          <line
            key={`${start.x},${start.y},${end.x},${end.y}`}
            x1={start.x}
            y1={start.y}
            x2={end.x}
            y2={end.y}
            className={KEY_LINE}
            strokeLinecap="round"
          />
        );
      })}
    </>
  );
}
