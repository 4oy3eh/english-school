import { Trans, useLingui } from "@lingui/react/macro";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from "@/components/ui/popover";
import type { PoolOption, PublicItem } from "../api/generated/api.ts";
import { letterAt } from "./items/letters.ts";
import { type PublicOf, TextField } from "./items/parts.tsx";
import { Struck } from "./Struck.tsx";

/**
 * A numbered gap in a text as the exams print it: "(19) ........" (dots,
 * an ellipsis or underscores). "(0) for", "(0) ......" and "(example)
 * phoned" are examples, not gaps (`EXAMPLE`).
 */
const GAP = /\((\d+)\)\s*(?:\.{2,}|…+|_{2,})/gu;

/** The number of the example gap, printed like a gap in some papers (B2 First). */
const EXAMPLE = "0";

/**
 * The theme of a gap's chooser: only students answer, and it opens in a
 * portal, outside the preview's student frame.
 */
const STUDENT_THEME = "student";

/** The kinds of question a gap in the text answers. */
type GapItem = PublicOf<"single_choice"> | PublicOf<"matching"> | PublicOf<"gap_fill">;

/** A question of the section with its id. */
interface Entry {
  /** The item's id. */
  id: number;
  /** The question. */
  item: PublicItem;
}

/** What the gaps of a text need from their section: the questions and their answers. */
export interface GapContext {
  /** The section's questions, one per gap in order. */
  items: Entry[];
  /** The answer of a question ("" for none). */
  valueOf: (itemId: number) => string;
  /** The user chose or typed an answer. */
  onAnswer: (itemId: number, answer: string) => void;
  /** Answers cannot change now (or are shown to be read): the gaps only show them. */
  locked: boolean;
  /** The pool a matching question chooses from. */
  pool: PoolOption[];
  /** How many questions chose each pool letter. */
  uses: ReadonlyMap<string, number>;
  /** Whether options are lettered in the order shown (a student's test). */
  ownOrder: boolean;
}

/** A gap of the text: its printed number and its place among the gaps. */
interface GapMark {
  /** The number printed in it. */
  gap: string;
  /** Its place among the text's gaps (0 first), which is its question's. */
  place: number;
}

/** The text split at its gaps: text runs and gaps, in order. */
function splitAtGaps(text: string): (string | GapMark)[] {
  const parts: (string | GapMark)[] = [];
  let from = 0;
  let place = 0;
  for (const match of text.matchAll(GAP)) {
    if (match[1] === EXAMPLE) {
      continue;
    }
    parts.push(text.slice(from, match.index), { gap: match[1] ?? "", place });
    from = match.index + match[0].length;
    place += 1;
  }
  parts.push(text.slice(from));
  return parts;
}

/** Whether a question can be answered in a gap of the text. */
function isGapItem(item: PublicItem): item is GapItem {
  return (
    item.item_type === "single_choice" ||
    item.item_type === "matching" ||
    item.item_type === "gap_fill"
  );
}

/** What a gap shows of an answer: the option's words, or what was typed. */
function shownAnswer(item: GapItem, value: string, context: GapContext): string {
  if (value === "" || item.item_type === "gap_fill") {
    return value;
  }
  if (item.item_type === "matching") {
    const option = context.pool.find((each) => each.key === value);
    return option?.text || value;
  }
  const place = item.options.findIndex((option) => option.key === value);
  const option = item.options[place];
  if (option === undefined) {
    return value;
  }
  return option.kind === "text" ? option.text : context.ownOrder ? letterAt(place) : option.key;
}

/**
 * A text with numbered gaps: a choice's gap is a button with its number
 * and answer that opens a chooser in place (the options of a single
 * choice, the pool of a matching question struck through as chosen); a
 * gap to write in is a field in the line. The questions
 * under the text show the same answers. When the gaps and the questions do
 * not pair up one to one, the text shows as printed. The text is marked
 * `data-passage` for the runner's paragraphs (`runner/reading.ts`).
 */
export function GappedText({ text, context }: { text: string; context: GapContext }) {
  const parts = splitAtGaps(text);
  const gaps = parts.filter((part) => typeof part !== "string").length;
  const items = context.items;
  if (gaps === 0 || gaps !== items.length || !items.every((entry) => isGapItem(entry.item))) {
    return (
      <p data-passage className="max-w-xl whitespace-pre-wrap">
        {text}
      </p>
    );
  }
  return (
    <p data-passage className="max-w-xl leading-loose whitespace-pre-wrap">
      {parts.map((part, index) => {
        if (typeof part === "string") {
          return part;
        }
        const entry = items[part.place];
        return entry && isGapItem(entry.item) ? (
          <Gap key={index} number={part.gap} id={entry.id} item={entry.item} context={context} />
        ) : null;
      })}
    </p>
  );
}

/** One gap: its number and answer, a button that opens its chooser unless locked. */
function Gap({
  number,
  id,
  item,
  context,
}: {
  number: string;
  id: number;
  item: GapItem;
  context: GapContext;
}) {
  const { t } = useLingui();
  const [open, setOpen] = useState(false);
  const shown = shownAnswer(item, context.valueOf(id), context);
  const content = (
    <>
      <span>({number})</span>{" "}
      {shown ? (
        <span>{shown}</span>
      ) : (
        <>
          <span aria-hidden>______</span>
          <span className="sr-only">{t`no answer`}</span>
        </>
      )}
    </>
  );
  if (context.locked) {
    return (
      <span data-gap className="rounded-md border px-2 py-1 font-medium">
        {content}
      </span>
    );
  }
  if (item.item_type === "gap_fill") {
    return <TypedGap number={number} id={id} item={item} context={context} />;
  }
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        data-gap
        data-item={id}
        className="mx-0.5 inline-block rounded-md border border-primary px-2 align-baseline font-medium text-primary outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        {content}
      </PopoverTrigger>
      <PopoverContent data-theme={STUDENT_THEME} className="w-auto max-w-sm text-base">
        <PopoverTitle>{t`Gap ${number}`}</PopoverTitle>
        <Chooser id={id} item={item} context={context} onDone={() => setOpen(false)} />
      </PopoverContent>
    </Popover>
  );
}

/** The chooser of a gap: by the kind of its question. */
function Chooser({
  id,
  item,
  context,
  onDone,
}: {
  id: number;
  item: Exclude<GapItem, PublicOf<"gap_fill">>;
  context: GapContext;
  onDone: () => void;
}) {
  const value = context.valueOf(id);
  const choose = (answer: string) => {
    context.onAnswer(id, answer);
    onDone();
  };
  switch (item.item_type) {
    case "single_choice":
      return (
        <Choices
          value={value}
          onChoose={choose}
          choices={item.options.map((option, place) => ({
            key: option.key,
            letter: context.ownOrder ? letterAt(place) : option.key,
            text: option.kind === "text" ? option.text : (option.alt ?? ""),
            uses: 0,
          }))}
        />
      );
    case "matching":
      return (
        <Choices
          value={value}
          onChoose={choose}
          canClear
          choices={context.pool.map((option) => ({
            key: option.key,
            letter: option.key,
            text: option.text,
            uses: context.uses.get(option.key) ?? 0,
          }))}
        />
      );
  }
}

/** An option of a gap's chooser. */
interface Choice {
  /** The answer it gives. */
  key: string;
  /** The letter shown. */
  letter: string;
  /** Its words. */
  text: string;
  /** How many questions chose it (a pool's strike-through). */
  uses: number;
}

/** The options of a gap as buttons, the chosen one pressed; "Clear the answer" for a pool. */
function Choices({
  value,
  choices,
  onChoose,
  canClear = false,
}: {
  value: string;
  choices: Choice[];
  onChoose: (answer: string) => void;
  canClear?: boolean;
}) {
  return (
    <div className="flex flex-col gap-1">
      {choices.map((choice) => (
        <Button
          key={choice.key}
          variant={choice.key === value ? "secondary" : "ghost"}
          aria-pressed={choice.key === value}
          onClick={() => onChoose(choice.key)}
          className="h-auto justify-start text-left whitespace-normal"
        >
          <Struck uses={choice.uses}>
            <strong className="font-semibold">{choice.letter}</strong> {choice.text}
          </Struck>
        </Button>
      ))}
      {canClear && value !== "" ? (
        <Button variant="outline" onClick={() => onChoose("")}>
          <Trans>Clear the answer</Trans>
        </Button>
      ) : null}
    </div>
  );
}

/**
 * A gap the student writes in: its number and a field in the line of the
 * text (sent on Enter or when it loses focus, as the question's field
 * under the text, which shows the same answer).
 */
function TypedGap({
  number,
  id,
  item,
  context,
}: {
  number: string;
  id: number;
  item: PublicOf<"gap_fill">;
  context: GapContext;
}) {
  const { t } = useLingui();
  return (
    <span data-gap data-item={id} className="mx-0.5 whitespace-nowrap">
      <span className="font-medium text-primary">({number})</span>{" "}
      <TextField
        name={`gap-${id}`}
        value={context.valueOf(id)}
        onChange={(answer) => context.onAnswer(id, answer)}
        disabled={false}
        numeric={item.numeric}
        aria-label={t`Gap ${number}`}
        className="inline-flex w-36 max-w-full align-baseline"
      />
    </span>
  );
}
