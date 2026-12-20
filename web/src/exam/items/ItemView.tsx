import { Trans } from "@lingui/react/macro";
import type { ExamItem } from "../../api/generated/api.ts";
import { ChoiceItem } from "./ChoiceItem.tsx";
import { GapItem } from "./GapItem.tsx";
import { KeyWordItem } from "./KeyWordItem.tsx";
import { MarkRowItem } from "./MarkRowItem.tsx";
import { MatchingItem } from "./MatchingItem.tsx";
import type { FieldProps } from "./parts.tsx";
import { WritingItem } from "./WritingItem.tsx";

/** What a section tells each of its items besides the item itself. */
export interface ItemContext {
  /** Exam id, for the pictures. */
  examId: number;
  /** Whether to show the answer key and the marks. */
  showAnswers: boolean;
  /** Whether items a person marks (writing) take an answer here. */
  openTasks: boolean;
  /** Letters of the section's matching pool. */
  poolKeys: string[];
  /** Pool letters other items took, when each fits only once. */
  usedKeys: string[];
}

/** One question with its input and, when asked, its answer key. */
export function ItemView({
  examItem,
  field,
  context,
}: {
  examItem: ExamItem;
  field: FieldProps;
  context: ItemContext;
}) {
  const { examId, showAnswers } = context;
  const { item } = examItem;
  switch (item.item_type) {
    case "single_choice":
      return <ChoiceItem examId={examId} item={item} showAnswers={showAnswers} {...field} />;
    case "gap_fill":
      return <GapItem examId={examId} item={item} showAnswers={showAnswers} {...field} />;
    case "matching":
      return (
        <MatchingItem
          item={item}
          keys={context.poolKeys}
          used={context.usedKeys}
          showAnswers={showAnswers}
          {...field}
        />
      );
    case "key_word_transformation":
      return <KeyWordItem item={item} showAnswers={showAnswers} {...field} />;
    case "open_writing":
      return (
        <WritingItem
          item={item}
          showAnswers={showAnswers}
          takesAnswer={context.openTasks}
          {...field}
        />
      );
    case "mark_toggle":
      return <MarkRowItem examId={examId} item={item} showAnswers={showAnswers} {...field} />;
    case "colour_task":
    case "drawing":
      return <NotShownYet questionType={item.item_type} />;
  }
}

/** A question drawn on a canvas, which comes with step 2.1b. */
function NotShownYet({ questionType }: { questionType: string }) {
  return (
    <p className="text-muted-foreground">
      <Trans>This question type ({questionType}) cannot be shown yet.</Trans>
    </p>
  );
}
