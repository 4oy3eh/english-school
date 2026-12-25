import type { Item, PublicItem } from "../../api/generated/api.ts";
import { ChoiceItem } from "./ChoiceItem.tsx";
import { ColourItem } from "./ColourItem.tsx";
import { DrawingItem } from "./DrawingItem.tsx";
import { GapItem } from "./GapItem.tsx";
import { KeyWordItem } from "./KeyWordItem.tsx";
import { MarkRowItem } from "./MarkRowItem.tsx";
import { MatchingItem } from "./MatchingItem.tsx";
import type { FieldProps, KeyedOf } from "./parts.tsx";
import { WritingItem } from "./WritingItem.tsx";

/** What a section tells each of its items besides the item itself. */
export interface ItemContext {
  /** Exam id, for the pictures. */
  examId: number;
  /** Whether items a person marks (writing, colouring, drawing) take an answer here. */
  openTasks: boolean;
  /** Letters of the section's matching pool. */
  poolKeys: string[];
  /** How many items chose each pool letter (struck through as chosen, "Rule icy"). */
  uses: ReadonlyMap<string, number>;
  /**
   * Whether a single choice's options come in the student's own order (a
   * student's test, where they may be shuffled): their letters then follow
   * the order shown, A first, whatever key each option has.
   */
  ownOrder: boolean;
}

/** Whether a question with its key is of the given type. */
function isOfType<T extends Item["item_type"]>(item: Item, type: T): item is KeyedOf<T> {
  return item.item_type === type;
}

/** The question with its key when it has one of the given type. */
function keyOf<T extends Item["item_type"]>(
  keyed: Item | undefined,
  type: T,
): KeyedOf<T> | undefined {
  return keyed !== undefined && isOfType(keyed, type) ? keyed : undefined;
}

/**
 * One question with its input; `keyed` (the same question with its key,
 * when the page shows answers) adds the key and the marks.
 */
export function ItemView({
  item,
  keyed,
  field,
  context,
}: {
  item: PublicItem;
  keyed: Item | undefined;
  field: FieldProps;
  context: ItemContext;
}) {
  const { examId, openTasks } = context;
  switch (item.item_type) {
    case "single_choice":
      return (
        <ChoiceItem
          examId={examId}
          item={item}
          keyed={keyOf(keyed, item.item_type)}
          ownOrder={context.ownOrder}
          {...field}
        />
      );
    case "gap_fill":
      return (
        <GapItem examId={examId} item={item} keyed={keyOf(keyed, item.item_type)} {...field} />
      );
    case "matching": {
      const pool = { keys: context.poolKeys, uses: context.uses };
      return <MatchingItem item={item} keyed={keyOf(keyed, item.item_type)} {...pool} {...field} />;
    }
    case "key_word_transformation":
      return <KeyWordItem item={item} keyed={keyOf(keyed, item.item_type)} {...field} />;
    case "mark_toggle":
      return (
        <MarkRowItem examId={examId} item={item} keyed={keyOf(keyed, item.item_type)} {...field} />
      );
    default:
      return (
        <OpenTask item={item} keyed={keyed} examId={examId} openTasks={openTasks} field={field} />
      );
  }
}

/** The questions a person marks: writing, colouring and drawing. */
function OpenTask({
  item,
  keyed,
  examId,
  openTasks,
  field,
}: {
  item: Extract<PublicItem, { item_type: "open_writing" | "colour_task" | "drawing" }>;
  keyed: Item | undefined;
  examId: number;
  openTasks: boolean;
  field: FieldProps;
}) {
  switch (item.item_type) {
    case "open_writing":
      return (
        <WritingItem
          item={item}
          keyed={keyOf(keyed, item.item_type)}
          takesAnswer={openTasks}
          {...field}
        />
      );
    case "colour_task":
      return (
        <ColourItem
          examId={examId}
          item={item}
          keyed={keyOf(keyed, item.item_type)}
          takesAnswer={openTasks}
          {...field}
        />
      );
    case "drawing":
      return (
        <DrawingItem
          examId={examId}
          item={item}
          keyed={keyOf(keyed, item.item_type)}
          takesAnswer={openTasks}
          {...field}
        />
      );
  }
}
