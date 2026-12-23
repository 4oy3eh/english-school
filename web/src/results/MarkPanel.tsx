import { Trans, useLingui } from "@lingui/react/macro";
import { CircleCheck, CircleX, Clock, CircleDot } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { TextField } from "@/components/TextField";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { Note, WorkMark, WritingWork } from "../api/generated/api.ts";
import { AddToKey, type KeyAnswer } from "./AddToKey.tsx";
import { marksText } from "./marks.ts";
import { WritingMarks } from "./WritingMarks.tsx";

/** A change the teacher makes to one item. */
export type MarkChange =
  | { kind: "set"; itemId: number; awarded: number }
  | { kind: "clear"; itemId: number }
  | { kind: "pick"; itemId: number }
  | { kind: "subscale"; itemId: number; name: string; mark: number | null }
  | { kind: "ask"; itemId: number };

/** What the panel may do: change the marks, and the state of the last change. */
export interface Marking {
  /** Whether the work is marked at its last stop, so its marks may change. */
  editable: boolean;
  /** Sends a change. */
  change: (change: MarkChange) => void;
  /** What went wrong with the last change, under its item. */
  problemOf: (itemId: number) => ReactNode;
  /** The answer to a gap the key marked down, which may go into the key. */
  keyAnswerOf: (mark: WorkMark) => KeyAnswer | null;
  /** The subscales of a written task marked on its Cambridge scale. */
  writingOf: (itemId: number) => WritingWork | undefined;
}

/**
 * Under an item of a student's work: its marks with an icon and a word,
 * why the key gave them, whether the teacher set them, its role in a
 * "choose one" group, and the controls to change them.
 */
export function MarkPanel({ mark, marking }: { mark: WorkMark; marking: Marking }) {
  const writing = marking.writingOf(mark.item_id);
  return (
    <div className="flex flex-col gap-3 rounded-md bg-muted px-3 py-2">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <Verdict mark={mark} />
        <ChoiceBadge mark={mark} />
      </div>
      {mark.note ? (
        <p>
          <NoteText note={mark.note} />
        </p>
      ) : null}
      {mark.by_teacher && !writing ? <ByTeacher mark={mark} /> : null}
      {writing && mark.choice !== "unchosen" ? (
        <WritingMarks writing={writing} marking={marking} />
      ) : null}
      {marking.editable && mark.choice !== "unchosen" ? (
        <Controls mark={mark} marking={marking} bySubscales={writing !== undefined} />
      ) : null}
      {marking.problemOf(mark.item_id)}
    </div>
  );
}

/** The marks as an icon, a word and "4 of 5". */
function Verdict({ mark }: { mark: WorkMark }) {
  const { i18n } = useLingui();
  if (mark.awarded === null || mark.awarded === undefined) {
    return (
      <span className="inline-flex items-center gap-1 font-medium">
        <Clock aria-hidden className="size-4 shrink-0 text-warning" />
        <Trans>Waits for your marks</Trans>
      </span>
    );
  }
  const given = marksText(mark.awarded, i18n.locale);
  const most = marksText(mark.max, i18n.locale);
  const word =
    mark.awarded >= mark.max ? (
      <>
        <CircleCheck aria-hidden className="size-4 shrink-0 text-success" />
        <Trans>Right</Trans>
      </>
    ) : mark.awarded === 0 ? (
      <>
        <CircleX aria-hidden className="size-4 shrink-0 text-destructive" />
        <Trans>Wrong</Trans>
      </>
    ) : (
      <>
        <CircleDot aria-hidden className="size-4 shrink-0 text-warning" />
        <Trans>Partly right</Trans>
      </>
    );
  return (
    <span className="inline-flex items-center gap-1 font-medium">
      {word}
      <span className="font-normal tabular-nums">
        <Trans>
          ({given} of {most})
        </Trans>
      </span>
    </span>
  );
}

/** The role of a task of a "choose one" group. */
function ChoiceBadge({ mark }: { mark: WorkMark }) {
  switch (mark.choice) {
    case "counts":
      return (
        <Badge variant="secondary">
          <Trans>this task counts</Trans>
        </Badge>
      );
    case "extra":
      return (
        <Badge variant="outline">
          <Trans>written, not counted</Trans>
        </Badge>
      );
    case "unchosen":
      return (
        <Badge variant="outline">
          <Trans>not chosen</Trans>
        </Badge>
      );
    default:
      return null;
  }
}

/** Why the key gave its marks, in the teacher's language. */
function NoteText({ note }: { note: Note }) {
  switch (note.code) {
    case "blank":
      return <Trans>No answer.</Trans>;
    case "two_answers":
      return <Trans>Two answers in one: the key takes one.</Trans>;
    case "too_many_words": {
      const { count, most } = note;
      return (
        <Trans>
          {count} words: the gap takes at most {most}.
        </Trans>
      );
    }
    case "partial":
      return <Trans>A partial answer of the key.</Trans>;
    case "word_count": {
      const { count, fewest, most } = note;
      return (
        <Trans>
          {count} words with the key word: {fewest} to {most} are allowed.
        </Trans>
      );
    }
    case "key_word_missing":
      return <Trans>The key word is missing or changed.</Trans>;
    case "halves": {
      const right = note.right;
      return <Trans>Right halves: {right} of 2.</Trans>;
    }
  }
}

/** That the teacher set the marks, with what the key gave. */
function ByTeacher({ mark }: { mark: WorkMark }) {
  const { i18n } = useLingui();
  if (mark.by_key === null || mark.by_key === undefined) {
    return (
      <p>
        <Trans>Marked by you.</Trans>
      </p>
    );
  }
  const byKey = marksText(mark.by_key, i18n.locale);
  return (
    <p>
      <Trans>Marked by you; the key gave {byKey}.</Trans>
    </p>
  );
}

/**
 * The ways to change the marks: "Count this task" for a task written but
 * not counted; "Mark right" or "Mark wrong" for a one-mark question of the
 * key; else a field with the marks. "Use the key's mark" undoes the
 * teacher's. "Add this answer to the key" for a gap the key marked down.
 */
function Controls({
  mark,
  marking,
  bySubscales,
}: {
  mark: WorkMark;
  marking: Marking;
  /** Marked by its subscales, so no field for the sum. */
  bySubscales: boolean;
}) {
  const itemId = mark.item_id;
  const keyed = mark.by_key !== null && mark.by_key !== undefined;
  const keyAnswer = marking.keyAnswerOf(mark);
  return (
    <div className="flex flex-wrap items-end gap-2">
      {mark.choice === "extra" ? (
        <Button
          type="button"
          variant="outline"
          onClick={() => marking.change({ kind: "pick", itemId })}
        >
          <Trans>Count this task instead</Trans>
        </Button>
      ) : null}
      {bySubscales ? null : keyed && mark.max === 1 ? (
        <FlipButton mark={mark} marking={marking} />
      ) : (
        <MarksForm
          // A new mark from the server starts the field again.
          key={String(mark.awarded)}
          mark={mark}
          marking={marking}
        />
      )}
      {keyed && mark.by_teacher ? (
        <Button
          type="button"
          variant="ghost"
          // A long translation wraps instead of leaving the panel on a phone.
          className="h-auto min-h-11 max-w-full py-2 whitespace-normal"
          onClick={() => marking.change({ kind: "clear", itemId })}
        >
          <Trans>Use the key's mark</Trans>
        </Button>
      ) : null}
      {keyAnswer ? <AddToKey of={keyAnswer} /> : null}
    </div>
  );
}

/** "Mark right" for a one-mark question marked wrong, "Mark wrong" for one marked right. */
function FlipButton({ mark, marking }: { mark: WorkMark; marking: Marking }) {
  const right = (mark.awarded ?? 0) >= mark.max;
  return (
    <Button
      type="button"
      variant="outline"
      onClick={() =>
        marking.change({ kind: "set", itemId: mark.item_id, awarded: right ? 0 : mark.max })
      }
    >
      {right ? <Trans>Mark wrong</Trans> : <Trans>Mark right</Trans>}
    </Button>
  );
}

/** The marks typed from 0 to the item's maximum, in halves, and "Save the mark". */
function MarksForm({ mark, marking }: { mark: WorkMark; marking: Marking }) {
  const { i18n } = useLingui();
  const [text, setText] = useState(
    mark.awarded === null || mark.awarded === undefined ? "" : String(mark.awarded),
  );
  const [wrong, setWrong] = useState(false);
  const most = marksText(mark.max, i18n.locale);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const awarded = Number(text.replace(",", "."));
    if (text.trim() === "" || !Number.isFinite(awarded) || awarded < 0 || awarded > mark.max) {
      setWrong(true);
      return;
    }
    setWrong(false);
    marking.change({ kind: "set", itemId: mark.item_id, awarded });
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <div className="flex flex-wrap items-end gap-2">
        <TextField
          id={`marks-${mark.item_id}`}
          label={<Trans>Marks, 0 to {most}</Trans>}
          inputMode="decimal"
          className="w-32"
          value={text}
          onChange={(event) => setText(event.target.value)}
          aria-invalid={wrong || undefined}
        />
        <Button type="submit">
          <Trans>Save the mark</Trans>
        </Button>
      </div>
      {wrong ? (
        <Problem>
          <Trans>Type marks from 0 to {most}.</Trans>
        </Problem>
      ) : null}
    </form>
  );
}
