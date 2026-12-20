import { useLingui } from "@lingui/react/macro";
import type { Item } from "../../api/generated/api.ts";
import { Answer, type FieldProps, Images, ItemMeta, NotInLesson } from "./parts.tsx";
import { PictureAnswer } from "./PictureAnswer.tsx";

/** A colouring task (one variant of the generated `Item`). */
type Colouring = Extract<Item, { item_type: "colour_task" }>;

/**
 * A picture to colour (Young Learners): the task, then the picture, which
 * opens the drawing window with the task's colours and an eraser. Without
 * `takesAnswer` (a lesson) only the picture and why it takes no answer.
 * `showAnswers` adds the key, the marks and who marks it.
 */
export function ColourItem({
  examId,
  item,
  showAnswers,
  takesAnswer,
  ...field
}: FieldProps & { examId: number; item: Colouring; showAnswers: boolean; takesAnswer: boolean }) {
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
      {showAnswers ? (
        <>
          {item.key ? <Answer text={item.key} /> : null}
          <ItemMeta points={item.points} notes={[t`marked by the teacher`]} />
        </>
      ) : null}
    </div>
  );
}
