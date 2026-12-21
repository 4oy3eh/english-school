import { Trans, useLingui } from "@lingui/react/macro";
import { ArrowDown, ArrowUp, Trash2 } from "lucide-react";
import { useId, useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Button } from "@/components/ui/button";
import { type ExamItem, type Item, type Problem, setItem } from "../api/generated/api.ts";
import { EditorBlock } from "./EditorBlock.tsx";
import { ItemFields } from "./ItemFields.tsx";
import { ProblemList } from "./Problems.tsx";
import { useAutosave } from "./saves.ts";
import { isEdited } from "./templates.ts";
import { useRefreshExam } from "./useChange.ts";

/** What the section lets a question do. */
export interface ItemPlace {
  /** Its number in the section, from 1. */
  number: number;
  /** Moves it up; none when it is first or the order is fixed. */
  up: (() => void) | null;
  /** Moves it down; none when it is last or the order is fixed. */
  down: (() => void) | null;
  /** Removes it; resolves to whether the server did. */
  remove: () => Promise<boolean>;
}

/**
 * A question of the draft: its number, buttons that move or delete it,
 * what to fix in it, and its fields, saved as the teacher types.
 */
export function ItemEditor({
  examId,
  examItem,
  poolKeys,
  problems,
  place,
}: {
  examId: number;
  examItem: ExamItem;
  poolKeys: string[];
  problems: Problem[];
  place: ItemPlace;
}) {
  const number = place.number;
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className="flex flex-col gap-4 border-t pt-4">
      <div className="flex flex-wrap items-center gap-2">
        <h3 id={headingId} className="font-semibold">
          <Trans>Question {number}</Trans>
        </h3>
        <ItemActions place={place} />
      </div>
      <ProblemList problems={problems} />
      {isEdited(examItem.item) ? (
        <EditedItem
          examId={examId}
          itemId={examItem.id}
          start={examItem.item}
          poolKeys={poolKeys}
        />
      ) : (
        <p className="text-muted-foreground">
          <Trans>This type of question cannot be edited here yet. The preview shows it.</Trans>
        </p>
      )}
    </section>
  );
}

/** The fields of a question, saved a second after the typing stops. */
function EditedItem({
  examId,
  itemId,
  start,
  poolKeys,
}: {
  examId: number;
  itemId: number;
  start: Extract<Item, { item_type: "single_choice" | "gap_fill" | "matching" }>;
  poolKeys: string[];
}) {
  const [item, setTyped] = useState(start);
  const refresh = useRefreshExam(examId);
  const save = useAutosave(`item-${itemId}`, item, async (value) => {
    const response = await setItem(examId, itemId, value);
    if (response.status !== 204) {
      return false;
    }
    void refresh();
    return true;
  });
  return (
    <EditorBlock save={save}>
      <ItemFields
        examId={examId}
        id={`item-${itemId}`}
        item={item}
        poolKeys={poolKeys}
        onChange={setTyped}
      />
    </EditorBlock>
  );
}

/** Move up, move down and delete, the last after a question. */
function ItemActions({ place }: { place: ItemPlace }) {
  const { t } = useLingui();
  const [asking, setAsking] = useState(false);
  const [failed, setFailed] = useState(false);
  const [pending, setPending] = useState(false);
  const number = place.number;
  const remove = async () => {
    setPending(true);
    const done = await place.remove();
    setPending(false);
    setFailed(!done);
    if (done) {
      setAsking(false);
    }
  };
  return (
    <div className="ml-auto flex gap-1">
      {place.up || place.down ? (
        <>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            aria-label={t`Move question ${number} up`}
            disabled={place.up === null}
            onClick={() => place.up?.()}
          >
            <ArrowUp aria-hidden />
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            aria-label={t`Move question ${number} down`}
            disabled={place.down === null}
            onClick={() => place.down?.()}
          >
            <ArrowDown aria-hidden />
          </Button>
        </>
      ) : null}
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={t`Delete question ${number}`}
        onClick={() => (setFailed(false), setAsking(true))}
      >
        <Trash2 aria-hidden />
      </Button>
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={<Trans>Delete question {number}?</Trans>}
        text={<Trans>Its text and answer key leave this draft.</Trans>}
        keep={<Trans>Keep the question</Trans>}
        act={<Trans>Delete the question</Trans>}
        pending={pending}
        problem={failed ? <Trans>The question was not deleted. Reload the page.</Trans> : null}
        onAct={() => void remove()}
      />
    </div>
  );
}
