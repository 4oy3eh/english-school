/**
 * What the runner page records about the student's behaviour (step 3.4a):
 * leaving the page, the window losing focus, answer moments, pastes and
 * text that came in without typing. Text copied inside the test may be
 * pasted, as in Cambridge's digital exam; text from outside is refused.
 * No typed text, clipboard text or key is ever recorded, only lengths.
 */
import { useEffect, useRef, useState } from "react";
import { EventRecorder, type Recorded } from "./recorder.ts";

/** Input types the paste and drop listeners already handle. */
const PASTE_INPUTS = new Set(["insertFromPaste", "insertFromDrop", "insertFromPasteAsQuotation"]);

/**
 * Fewest characters of one input that count as text that came in without
 * typing; a word replaced by autocorrect or typed by swiping stays below.
 */
const INSERT_MIN_CHARS = 12;

/** An item's answer moments closer than this are one. */
const ANSWER_GAP_MS = 2000;

/** How long the note about a refused paste stays. */
const NOTE_MS = 5000;

/** Most texts copied in the test that are remembered. */
const MAX_COPIED = 50;

/** The item of the question that holds `target`, if any. */
function itemOf(target: EventTarget | null): number | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  const question = target.closest('[id^="question-"]');
  const id = Number(question?.id.slice("question-".length));
  return Number.isInteger(id) && id > 0 ? id : undefined;
}

/** Text as it is compared: line ends and outer spaces aside. */
function normal(text: string): string {
  return text.replaceAll("\r\n", "\n").trim();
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
}

/** Whether pasted `text` comes from inside the test. */
function fromInside(text: string, memory: Memory): boolean {
  const pasted = normal(text);
  return (
    pasted === "" ||
    memory.copied.includes(pasted) ||
    normal(document.body.innerText).includes(pasted)
  );
}

/** Records an answer moment of `item` unless one was just recorded. */
function answer(recorder: EventRecorder, memory: Memory, item: number): void {
  const now = performance.now();
  const last = memory.answered.get(item);
  if (last === undefined || now - last >= ANSWER_GAP_MS) {
    memory.answered.set(item, now);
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
function presence(recorder: EventRecorder): Array<[EventTarget, string, EventListener]> {
  const visibility = () => {
    recorder.record({ kind: document.hidden ? "hidden" : "visible" });
    if (document.hidden) {
      recorder.sendNow();
    }
  };
  // Listened to while capturing, so the window also hears the focus of
  // every field inside it: only the window's own counts.
  const of = (kind: "blur" | "focus") => (event: Event) => {
    if (event.target === window) {
      recorder.record({ kind });
    }
  };
  return [
    [document, "visibilitychange", visibility],
    [window, "blur", of("blur")],
    [window, "focus", of("focus")],
    [window, "pagehide", () => recorder.sendNow()],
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
    const chars = normal(text).length;
    if (fromInside(text, memory)) {
      if (kind === "paste" && chars > 0) {
        recorder.record({ kind: "paste", chars, item_id: item });
      }
      return;
    }
    event.preventDefault();
    recorder.record({ kind: "paste_blocked", chars, item_id: item });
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

/** The listeners of typing in an answer. */
function typing(
  recorder: EventRecorder,
  memory: Memory,
): Array<[EventTarget, string, EventListener]> {
  const before = (event: Event) => {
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
    const added = length - (memory.lengths.get(event.target ?? document) ?? length);
    const unusual = unusualInput(event, added, item);
    if (unusual !== undefined) {
      recorder.record(unusual);
    }
    answer(recorder, memory, item);
  };
  return [
    [document, "beforeinput", before],
    [document, "input", input],
  ];
}

/**
 * Records the behaviour of the student on the runner page while it is
 * mounted. Returns `answered` (call it when an item's answer changes) and
 * whether a paste from outside the test was just refused, for a note.
 */
export function useBehaviour(attemptId: number): {
  answered: (itemId: number) => void;
  pasteRefused: boolean;
} {
  const [pasteRefused, setPasteRefused] = useState(false);
  const answeredRef = useRef<(itemId: number) => void>(() => {});
  useEffect(() => {
    const recorder = new EventRecorder(attemptId);
    const memory: Memory = {
      copied: [],
      dragging: false,
      lengths: new WeakMap(),
      answered: new Map(),
    };
    let note: ReturnType<typeof setTimeout> | undefined;
    const refused = () => {
      setPasteRefused(true);
      clearTimeout(note);
      note = setTimeout(() => setPasteRefused(false), NOTE_MS);
    };
    const listeners = [
      ...presence(recorder),
      ...clipboard(recorder, memory, refused),
      ...typing(recorder, memory),
    ];
    for (const [target, type, listener] of listeners) {
      target.addEventListener(type, listener, true);
    }
    answeredRef.current = (itemId) => answer(recorder, memory, itemId);
    return () => {
      for (const [target, type, listener] of listeners) {
        target.removeEventListener(type, listener, true);
      }
      clearTimeout(note);
      recorder.sendNow();
      recorder.stop();
    };
  }, [attemptId]);
  return { answered: (itemId) => answeredRef.current(itemId), pasteRefused };
}
