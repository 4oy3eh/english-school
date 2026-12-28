/**
 * What the runner page records about the student's behaviour (step 3.4a):
 * leaving the page, the window losing focus, answer moments, pastes and
 * text that came in without typing. Text copied inside the test may be
 * pasted, as in Cambridge's digital exam; text from outside is refused.
 * No typed text or key is ever recorded, only lengths; of the clipboard
 * only a refused paste's text, so a review can see what came from outside
 * (its first {@link MAX_REFUSED_TEXT} code points). A keyboard's text of
 * 12 or more characters at once (its clipboard panel, a dictation
 * committed whole) is refused and kept the same way, unless it is on the
 * page already: then it is an allowed `paste` with its `input_type`, not
 * text that came in without typing. How the text of each field arrived, letter by letter or a
 * word at once, is counted (`inputStats.ts`).
 * Where the student was (step 3.5b): every part shown (the review too) and
 * every question opened; and which paragraphs of a long text stayed on
 * screen (step 3.5c, measured by `reading.ts`); and whether the browser
 * translated the page (`translation.ts`).
 */
import { useEffect, useRef, useState } from "react";
import type { ParagraphRange } from "./reading.ts";
import { InputCounter, PASTE_INPUTS, PHRASE_MIN_CHARS } from "./inputStats.ts";
import { EventRecorder, type Recorded } from "./recorder.ts";
import { watchTranslation } from "./translation.ts";

/**
 * Fewest characters of one input that count as text that came in without
 * typing, and of a keyboard's text that is refused when it comes from
 * outside; a word replaced by autocorrect or typed by swiping stays below.
 */
const INSERT_MIN_CHARS = PHRASE_MIN_CHARS;

/** An item's answer moments closer than this are one. */
const ANSWER_GAP_MS = 2000;

/**
 * The same for a text typed in a text area (Writing): its revisions on the
 * server tell how it was written, the events only that it was being
 * written. The rules read an item's first answer, always recorded, and an
 * answer during a leave, which shows the student is back: the first answer
 * after leaving or coming back is recorded whatever the gap.
 */
const LONG_ANSWER_GAP_MS = 10_000;

/** What a click or a focus opens a question by: its fields, buttons and a gap's chooser. */
const CONTROL =
  "input, textarea, select, button, label, [role=radio], [role=checkbox], [role=combobox], [contenteditable=true], [data-item]";

/** Paragraph events closer than this: the later one is not recorded. */
const PARA_GAP_MS = 2000;

/** Most paragraph events of one page load. */
const MAX_PARAS = 600;

/** How long the note about a refused paste stays. */
const NOTE_MS = 5000;

/** Most texts copied in the test that are remembered. */
const MAX_COPIED = 50;

/** Most code points of a refused paste's text sent; the server takes no more. */
const MAX_REFUSED_TEXT = 4000;

/**
 * The item of the question that holds `target`, if any: a gap in a text
 * names its item (`data-item`), a question's block has its id.
 */
function itemOf(target: EventTarget | null): number | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  const holder = target.closest('[data-item], [id^="question-"]');
  const id = Number(
    holder instanceof HTMLElement && holder.dataset.item !== undefined
      ? holder.dataset.item
      : holder?.id.slice("question-".length),
  );
  return Number.isInteger(id) && id > 0 ? id : undefined;
}

/** Text as it is compared: line ends and outer spaces aside. */
function normal(text: string): string {
  return text.replaceAll("\r\n", "\n").trim();
}

/**
 * What a refused paste of `text` sends of it: its first
 * {@link MAX_REFUSED_TEXT} code points, with NUL and a lone surrogate
 * (which the server's JSON or database refuses, losing the whole batch)
 * replaced by U+FFFD, the length unchanged; none for an empty text.
 */
function refusedText(text: string): string | undefined {
  const points = Array.from(text, (point) =>
    point === "\0" || (point.length === 1 && point >= "\uD800" && point <= "\uDFFF")
      ? "\uFFFD"
      : point,
  );
  const kept = points.slice(0, MAX_REFUSED_TEXT).join("");
  return kept === "" ? undefined : kept;
}

/** The text selected for a copy: in a field, or on the page. */
function selectedText(target: EventTarget | null): string {
  if (
    (target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement) &&
    target.selectionStart !== null &&
    target.selectionEnd !== null
  ) {
    return target.value.slice(target.selectionStart, target.selectionEnd);
  }
  return document.getSelection()?.toString() ?? "";
}

/** What the page remembers between its events. */
interface Memory {
  /** Texts copied or cut inside the test. */
  copied: string[];
  /** A drag that started on this page is under way. */
  dragging: boolean;
  /** Each field's length before its last input. */
  lengths: WeakMap<EventTarget, number>;
  /** The last answer moment recorded per item. */
  answered: Map<number, number>;
  /** Items answered in a text area, whose answer moments are thinner. */
  long: Set<number>;
  /** The item of the last question opened on this page. */
  opened: number | undefined;
  /** The part last recorded as shown (`null`: the review), `undefined` before any. */
  shown: number | null | undefined;
  /** The page was left or came back since the last answer recorded: the next one is kept. */
  moved: boolean;
  /** The paragraphs last recorded on screen per part ("from-to"), while its text stays there. */
  read: Map<number, string>;
  /** Paragraph events recorded on this page load. */
  paras: number;
  /** When the last paragraph event was recorded (`performance.now()`). */
  paraAt: number;
  /** How the text of each field arrived, not sent yet. */
  inputs: InputCounter;
  /** The keyboard's coming input of the test's own text, let in: its field and length. */
  ownText: { field: EventTarget; chars: number } | undefined;
}

/** The text of every field on the page: the student's own answers. */
function fieldTexts(): string {
  return Array.from(
    document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input, textarea"),
    (field) => field.value,
  ).join("\n");
}

/**
 * Whether pasted `text` comes from inside the test: copied in it, shown on
 * the page, or in one of its fields (the student moving their own text).
 */
function fromInside(text: string, memory: Memory): boolean {
  const pasted = normal(text);
  return (
    pasted === "" ||
    memory.copied.includes(pasted) ||
    normal(document.body.innerText).includes(pasted) ||
    normal(fieldTexts()).includes(pasted)
  );
}

/** Records the counts of how every field's text arrived that are not sent yet. */
function flushInputs(recorder: EventRecorder, memory: Memory): void {
  for (const event of memory.inputs.flush()) {
    recorder.record(event);
  }
}

/** Records an answer moment of `item` unless one was just recorded. */
function answer(recorder: EventRecorder, memory: Memory, item: number): void {
  const now = performance.now();
  const last = memory.answered.get(item);
  const gap = memory.long.has(item) ? LONG_ANSWER_GAP_MS : ANSWER_GAP_MS;
  if (last === undefined || now - last >= gap || memory.moved) {
    memory.answered.set(item, now);
    memory.moved = false;
    recorder.record({ kind: "answer", item_id: item });
  }
}

/**
 * An input's event when it is text that came in without typing: a script's
 * input of any length, or one input of the user adding many characters at
 * once (an extension, dictation, autofill). Pastes and drops are the
 * clipboard listeners'; deleting and undoing add nothing new.
 */
function unusualInput(event: InputEvent, added: number, item: number): Recorded | undefined {
  const kind = event.inputType;
  if (PASTE_INPUTS.has(kind) || kind.startsWith("delete") || kind.startsWith("history")) {
    return undefined;
  }
  if (added < (event.isTrusted ? INSERT_MIN_CHARS : 1)) {
    return undefined;
  }
  return {
    kind: "insert",
    item_id: item,
    chars: added,
    input_type: kind.slice(0, 48),
    scripted: !event.isTrusted,
  };
}

/**
 * The event of a keyboard's text of `chars` characters that is the test's
 * own (on the page or in a field already): an allowed paste, as the
 * clipboard's own, with its input type so the review tells the two apart.
 */
function ownText(chars: number, item: number): Recorded {
  return { kind: "paste", chars, item_id: item, input_type: "insertText", scripted: false };
}

/** Whether `target` is a field the student types in. */
function isField(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLInputElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

/** The length of a field, or `undefined` when `target` is none. */
function lengthOf(target: EventTarget | null): number | undefined {
  return target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement
    ? target.value.length
    : undefined;
}

/** The listeners of page visibility and window focus. */
function presence(
  recorder: EventRecorder,
  memory: Memory,
): Array<[EventTarget, string, EventListener]> {
  const visibility = () => {
    recorder.record({ kind: document.hidden ? "hidden" : "visible" });
    memory.moved = true;
    if (document.hidden) {
      flushInputs(recorder, memory);
      recorder.sendNow();
    }
  };
  // Listened to while capturing, so the window also hears the focus of
  // every field inside it: only the window's own counts.
  const of = (kind: "blur" | "focus") => (event: Event) => {
    if (event.target === window) {
      recorder.record({ kind });
      memory.moved = true;
    }
  };
  return [
    [document, "visibilitychange", visibility],
    [window, "blur", of("blur")],
    [window, "focus", of("focus")],
    [
      window,
      "pagehide",
      () => {
        flushInputs(recorder, memory);
        recorder.sendNow();
      },
    ],
  ];
}

/** The listeners of copies, pastes and drops. */
function clipboard(
  recorder: EventRecorder,
  memory: Memory,
  refused: () => void,
): Array<[EventTarget, string, EventListener]> {
  const copy = (event: Event) => {
    const text = normal(selectedText(event.target));
    if (text !== "") {
      memory.copied = [...memory.copied.filter((each) => each !== text), text].slice(-MAX_COPIED);
    }
  };
  const take = (event: Event, text: string, kind: "paste" | "drop") => {
    if (!isField(event.target)) {
      return;
    }
    const item = itemOf(event.target);
    const pasted = normal(text);
    const chars = pasted.length;
    if (fromInside(text, memory)) {
      if (kind === "paste" && chars > 0) {
        recorder.record({ kind: "paste", chars, item_id: item });
      }
      return;
    }
    event.preventDefault();
    recorder.record({
      kind: "paste_blocked",
      chars,
      item_id: item,
      refused_text: refusedText(pasted),
    });
    refused();
  };
  return [
    [document, "copy", copy],
    [document, "cut", copy],
    [document, "dragstart", () => (memory.dragging = true)],
    [document, "dragend", () => (memory.dragging = false)],
    [
      document,
      "paste",
      (event) =>
        take(event, (event as ClipboardEvent).clipboardData?.getData("text") ?? "", "paste"),
    ],
    [
      document,
      "drop",
      (event) => {
        const text = (event as DragEvent).dataTransfer?.getData("text") ?? "";
        if (!memory.dragging) {
          take(event, text, "drop");
        }
        memory.dragging = false;
      },
    ],
  ];
}

/** A keyboard's text of {@link INSERT_MIN_CHARS} characters or more at once. */
interface KeyboardText {
  /** The text, line ends and outer spaces aside. */
  text: string;
  /** It is on the page or in a field already: the student's own, let in. */
  inside: boolean;
}

/**
 * A keyboard's input checked like a paste: one `insertText` of
 * {@link INSERT_MIN_CHARS} characters or more at once (the keyboard's
 * clipboard panel, a dictation committed whole, a long suggested word),
 * refused unless it is on the page already. A paste is the clipboard
 * listeners'.
 */
function keyboardText(event: Event, memory: Memory): KeyboardText | undefined {
  if (
    !(event instanceof InputEvent) ||
    !event.isTrusted ||
    !event.cancelable ||
    event.inputType !== "insertText" ||
    !isField(event.target)
  ) {
    return undefined;
  }
  const text = normal(event.data ?? "");
  return text.length >= INSERT_MIN_CHARS ? { text, inside: fromInside(text, memory) } : undefined;
}

/** The listeners of typing in an answer. */
function typing(
  recorder: EventRecorder,
  memory: Memory,
  refused: () => void,
): Array<[EventTarget, string, EventListener]> {
  const before = (event: Event) => {
    const keyboard = keyboardText(event, memory);
    memory.ownText =
      keyboard?.inside === true && event.target !== null
        ? { field: event.target, chars: keyboard.text.length }
        : undefined;
    if (keyboard !== undefined && !keyboard.inside) {
      event.preventDefault();
      recorder.record({
        kind: "paste_blocked",
        chars: keyboard.text.length,
        item_id: itemOf(event.target),
        refused_text: refusedText(keyboard.text),
        input_type: "insertText",
        scripted: false,
      });
      refused();
      return;
    }
    const length = lengthOf(event.target);
    if (event.target !== null && length !== undefined) {
      memory.lengths.set(event.target, length);
    }
  };
  const input = (event: Event) => {
    const item = itemOf(event.target);
    const length = lengthOf(event.target);
    if (item === undefined || length === undefined || !(event instanceof InputEvent)) {
      return;
    }
    if (event.target instanceof HTMLTextAreaElement) {
      memory.long.add(item);
    }
    const field = event.target ?? document;
    const added = length - (memory.lengths.get(field) ?? length);
    const own = memory.ownText?.field === event.target ? memory.ownText : undefined;
    memory.ownText = undefined;
    const unusual =
      own !== undefined && event.inputType === "insertText"
        ? ownText(own.chars, item)
        : unusualInput(event, added, item);
    if (unusual !== undefined) {
      recorder.record(unusual);
    }
    const full = memory.inputs.count(event, field, item, added);
    if (full !== undefined) {
      recorder.record(full);
    }
    answer(recorder, memory, item);
  };
  return [
    [document, "beforeinput", before],
    [document, "input", input],
    ...composing(recorder, memory),
  ];
}

/**
 * The listeners of a keyboard's composition (a word being typed on a
 * phone), which tell a replaced word, and of a field losing the focus,
 * which sends its counts.
 */
function composing(
  recorder: EventRecorder,
  memory: Memory,
): Array<[EventTarget, string, EventListener]> {
  return [
    [
      document,
      "compositionstart",
      (event) => {
        if (event.target !== null && event instanceof CompositionEvent) {
          memory.inputs.compositionStart(event.target, event.data);
        }
      },
    ],
    [
      document,
      "compositionend",
      (event) => {
        if (event.target !== null) {
          memory.inputs.compositionEnd(event.target);
        }
      },
    ],
    [
      document,
      "focusout",
      (event) => {
        if (isField(event.target)) {
          flushInputs(recorder, memory);
        }
      },
    ],
  ];
}

/**
 * The listeners of opening a question: a focus on one of its controls, or
 * a press on one (a button takes no focus on a click in Safari). Only a
 * question other than the last one opened counts.
 */
function opens(
  recorder: EventRecorder,
  memory: Memory,
): Array<[EventTarget, string, EventListener]> {
  const open = (event: Event) => {
    const control = event.target instanceof Element ? event.target.closest(CONTROL) : null;
    const item = itemOf(control);
    if (item !== undefined && item !== memory.opened) {
      memory.opened = item;
      recorder.record({ kind: "open", item_id: item });
    }
  };
  return [
    [document, "focusin", open],
    [document, "pointerdown", open],
  ];
}

/** Records the part shown (`null`: the review) unless it is the one recorded last. */
function show(recorder: EventRecorder, memory: Memory, part: number | null): void {
  if (part !== memory.shown) {
    memory.shown = part;
    recorder.record(part === null ? { kind: "part" } : { kind: "part", section_id: part });
  }
}

/**
 * Records the paragraphs of part `section` on screen since `pageMs`, unless
 * they are the ones recorded last while its text stayed on screen, one was
 * recorded under 2 s ago or the page load has 600 already. `null`: the text
 * left the screen, so the same paragraphs count again when they are back.
 */
function read(
  recorder: EventRecorder,
  memory: Memory,
  section: number,
  range: ParagraphRange | null,
  pageMs: number,
): void {
  if (range === null) {
    memory.read.delete(section);
    return;
  }
  const key = `${range.from}-${range.to}`;
  const now = performance.now();
  if (
    memory.read.get(section) === key ||
    memory.paras >= MAX_PARAS ||
    now - memory.paraAt < PARA_GAP_MS
  ) {
    return;
  }
  memory.read.set(section, key);
  memory.paras += 1;
  memory.paraAt = now;
  recorder.record(
    { kind: "para", section_id: section, para_from: range.from, para_to: range.to },
    pageMs,
  );
}

/** What a new page load remembers: nothing yet. */
function newMemory(): Memory {
  return {
    copied: [],
    dragging: false,
    lengths: new WeakMap(),
    answered: new Map(),
    long: new Set(),
    opened: undefined,
    shown: undefined,
    moved: false,
    read: new Map(),
    paras: 0,
    paraAt: Number.NEGATIVE_INFINITY,
    inputs: new InputCounter(),
    ownText: undefined,
  };
}

/** Adds every listener of the page while capturing; returns what removes them. */
function listen(recorder: EventRecorder, memory: Memory, refused: () => void): () => void {
  const listeners = [
    ...presence(recorder, memory),
    ...clipboard(recorder, memory, refused),
    ...typing(recorder, memory, refused),
    ...opens(recorder, memory),
  ];
  for (const [target, type, listener] of listeners) {
    target.addEventListener(type, listener, true);
  }
  return () => {
    for (const [target, type, listener] of listeners) {
      target.removeEventListener(type, listener, true);
    }
  };
}

/** The recorder of a page load and what it remembers. */
interface Recording {
  /** The recorder. */
  recorder: EventRecorder;
  /** What the listeners remember. */
  memory: Memory;
}

/** What the runner tells the recording of a part's text: see {@link read}. */
export type OnRead = (sectionId: number, range: ParagraphRange | null, pageMs: number) => void;

/**
 * Records the behaviour of the student on the runner page while it is
 * mounted, and `part`, the part on screen (its section id; `null` for the
 * review), each time it changes. Returns `answered` (call it when an item's
 * answer changes), `read` (call it with the paragraphs of a part's text on
 * screen) and whether a paste from outside the test was just refused, for a
 * note.
 */
export function useBehaviour(
  attemptId: number,
  part: number | null,
): {
  answered: (itemId: number) => void;
  read: OnRead;
  pasteRefused: boolean;
} {
  const [pasteRefused, setPasteRefused] = useState(false);
  const recording = useRef<Recording | null>(null);
  const partRef = useRef(part);
  useEffect(() => {
    const recorder = new EventRecorder(attemptId);
    const memory = newMemory();
    let note: ReturnType<typeof setTimeout> | undefined;
    const refused = () => {
      setPasteRefused(true);
      clearTimeout(note);
      note = setTimeout(() => setPasteRefused(false), NOTE_MS);
    };
    const unlisten = listen(recorder, memory, refused);
    const unwatch = watchTranslation((what, pageMs) => recorder.record(what, pageMs));
    recording.current = { recorder, memory };
    show(recorder, memory, partRef.current);
    return () => {
      unlisten();
      unwatch();
      clearTimeout(note);
      recording.current = null;
      flushInputs(recorder, memory);
      recorder.sendNow();
      recorder.stop();
    };
  }, [attemptId]);
  useEffect(() => {
    partRef.current = part;
    const current = recording.current;
    if (current !== null) {
      show(current.recorder, current.memory, part);
    }
  }, [part]);
  const answered = (itemId: number) => {
    const current = recording.current;
    if (current !== null) {
      answer(current.recorder, current.memory, itemId);
    }
  };
  const onRead: OnRead = (sectionId, range, pageMs) => {
    const current = recording.current;
    if (current !== null) {
      read(current.recorder, current.memory, sectionId, range, pageMs);
    }
  };
  return { answered, read: onRead, pasteRefused };
}
