/**
 * How the text of each answer field arrived (owner, 2026-12-28): on a
 * phone a word can come whole from the keyboard's suggestions, swipe
 * typing, autocorrect or dictation instead of letter by letter, and the
 * browser does not say which. So each input is counted by how much text it
 * added at once: one character (typed), 2–11 (a word), 12 or more (a
 * phrase), or a replacement (`insertReplacementText`, or a word being
 * composed that became another word). The counts of an item are sent as
 * one `input_stats` event when its field loses the focus, the page is
 * hidden or closed, or every {@link FLUSH_INPUTS} inputs. No text is kept,
 * only numbers; `docs/DECISIONS.md`, "How the text arrived".
 */
import type { InputStats } from "../api/generated/api.ts";
import type { Recorded } from "./recorder.ts";

/** Input types the paste and drop listeners already handle. */
export const PASTE_INPUTS = new Set([
  "insertFromPaste",
  "insertFromDrop",
  "insertFromPasteAsQuotation",
]);

/**
 * Fewest characters of one input that make a phrase, and that count as
 * text that came in without typing (the `insert` event).
 */
export const PHRASE_MIN_CHARS = 12;

/** An item's counts are sent once they hold this many inputs. */
const FLUSH_INPUTS = 500;

/** Most characters one number may hold; the server takes no more. */
const MAX_CHARS = 1_000_000;

/** How an input added its text. */
type Group = "typed" | "word" | "phrase" | "replaced";

/** Counts with nothing yet. */
function emptyStats(): InputStats {
  return {
    typed: 0,
    words: 0,
    word_chars: 0,
    phrases: 0,
    phrase_chars: 0,
    replaced: 0,
    replaced_chars: 0,
  };
}

/** Whether an input of `kind` adds text of the student's own field (not a paste, delete or undo). */
function adds(kind: string): boolean {
  return !(
    PASTE_INPUTS.has(kind) ||
    kind.startsWith("delete") ||
    kind.startsWith("history") ||
    kind.startsWith("format")
  );
}

/**
 * Whether a composition moving from `composed` to `data` replaced a word
 * rather than added to it or took letters off its end ("form" → "from").
 */
function replacedWord(composed: string | undefined, data: string): boolean {
  return (
    composed !== undefined &&
    composed !== "" &&
    data !== "" &&
    !data.startsWith(composed) &&
    !composed.startsWith(data)
  );
}

/**
 * The group of an input that changed its field's length by `added`, and the
 * characters it adds to that group; `composed` is the field's composition
 * before it. None for a paste, a delete, an undo or an input that added
 * nothing.
 */
function groupOf(
  event: InputEvent,
  added: number,
  composed: string | undefined,
): [Group, number] | undefined {
  const kind = event.inputType;
  const data = event.data ?? "";
  if (!adds(kind)) {
    return undefined;
  }
  if (kind === "insertReplacementText") {
    const text = data === "" ? (event.dataTransfer?.getData("text/plain") ?? "") : data;
    return ["replaced", text === "" ? Math.max(added, 0) : text.length];
  }
  if (kind === "insertCompositionText" && replacedWord(composed, data)) {
    return ["replaced", data.length];
  }
  if (added <= 0) {
    return undefined;
  }
  if (added === 1) {
    return ["typed", 1];
  }
  return added < PHRASE_MIN_CHARS ? ["word", added] : ["phrase", Math.min(added, MAX_CHARS)];
}

/** Adds one input of `group` adding `chars` to `stats`. */
function add(stats: InputStats, group: Group, chars: number): void {
  switch (group) {
    case "typed":
      stats.typed += 1;
      break;
    case "word":
      stats.words += 1;
      stats.word_chars += chars;
      break;
    case "phrase":
      stats.phrases += 1;
      stats.phrase_chars = Math.min(stats.phrase_chars + chars, MAX_CHARS);
      break;
    case "replaced":
      stats.replaced += 1;
      stats.replaced_chars = Math.min(stats.replaced_chars + chars, MAX_CHARS);
      break;
  }
}

/** The inputs `stats` holds. */
function inputs(stats: InputStats): number {
  return stats.typed + stats.words + stats.phrases + stats.replaced;
}

/** The counts of the fields of one page load, not sent yet. */
export class InputCounter {
  private readonly pending = new Map<number, InputStats>();
  private readonly composing = new WeakMap<EventTarget, string>();

  /** A composition starts in `field` on the text `data` (none, or a word taken up again). */
  compositionStart(field: EventTarget, data: string): void {
    this.composing.set(field, data);
  }

  /** The composition of `field` ended. */
  compositionEnd(field: EventTarget): void {
    this.composing.delete(field);
  }

  /**
   * Counts an input of `item`'s `field` that changed its length by
   * `added`; returns the item's event when its counts are full, to send now.
   */
  count(event: InputEvent, field: EventTarget, item: number, added: number): Recorded | undefined {
    const group = groupOf(event, added, this.composing.get(field));
    if (event.inputType === "insertCompositionText") {
      this.composing.set(field, event.data ?? "");
    }
    if (group === undefined) {
      return undefined;
    }
    const stats = this.pending.get(item) ?? emptyStats();
    add(stats, ...group);
    this.pending.set(item, stats);
    if (inputs(stats) < FLUSH_INPUTS) {
      return undefined;
    }
    this.pending.delete(item);
    return { kind: "input_stats", item_id: item, input_stats: stats };
  }

  /** The events of every item's counts not sent yet, which are then forgotten. */
  flush(): Recorded[] {
    const events: Recorded[] = [...this.pending].map(([item, stats]) => ({
      kind: "input_stats",
      item_id: item,
      input_stats: stats,
    }));
    this.pending.clear();
    return events;
  }
}
