import { useLingui } from "@lingui/react/macro";
import {
  Answer,
  type FieldProps,
  Images,
  ItemMeta,
  type KeyedOf,
  NotInLesson,
  type PublicOf,
} from "./parts.tsx";
import { PictureAnswer } from "./PictureAnswer.tsx";

/**
 * A picture to colour (Young Learners): the task, then the picture, which
 * opens the drawing window with the task's colours and an eraser. Without
 * `takesAnswer` (a lesson) only the picture and why it takes no answer.
 * `keyed` (the task with its key) adds the key, the marks and who marks it.
 */
export function ColourItem({
  examId,
  item,
  keyed,
  takesAnswer,
  ...field
}: FieldProps & {
  examId: number;
  item: PublicOf<"colour_task">;
  keyed: KeyedOf<"colour_task"> | undefined;
  takesAnswer: boolean;
}) {
  const { t } = useLingui();
  return (
    <div className="flex flex-col gap-2">
      <p className="whitespace-pre-wrap">{item.prompt}</p>
      {takesAnswer ? (
        <PictureAnswer
          examId={examId}
          assetId={item.asset_id}
          prompt={item.prompt}
          palette={item.palette}
          {...field}
        />
      ) : (
        <>
          <Images examId={examId} names={[item.asset_id]} />
          <NotInLesson />
        </>
      )}
      {keyed ? (
        <>
          {keyed.key ? <Answer text={keyed.key} /> : null}
          <ItemMeta points={keyed.points} notes={[t`marked by the teacher`]} />
        </>
      ) : null}
    </div>
  );
}
