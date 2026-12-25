/**
 * Highlighting in a part's passage, through the CSS Custom Highlight API
 * (Baseline 2025): the text is never changed, ranges are painted over it.
 * Ranges are stored in this browser as character offsets into the
 * passage's text, so they survive a reload. Without the API the tools are
 * not offered and the passage reads as before.
 */
import { type RefObject, useCallback, useEffect, useState } from "react";

/** The name of the highlight the stylesheet paints (`::highlight(test-highlight)`). */
const HIGHLIGHT_NAME = "test-highlight";

/** A highlighted run of the passage's text: start and end offsets. */
type Span = readonly [number, number];

/** Whether the browser can paint highlights. */
const SUPPORTED = typeof CSS !== "undefined" && "highlights" in CSS;

/**
 * The passage's text nodes in document order, without those of its gaps
 * (`data-gap`): a gap shows the answer, which changes, so offsets after it
 * would move.
 */
function textNodes(container: Node): Text[] {
  const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT, {
    acceptNode: (node) =>
      node.parentElement?.closest("[data-gap]")
        ? NodeFilter.FILTER_REJECT
        : NodeFilter.FILTER_ACCEPT,
  });
  const nodes: Text[] = [];
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    if (node instanceof Text) {
      nodes.push(node);
    }
  }
  return nodes;
}

/** The offset into the passage's text of a point in it. */
function offsetOf(nodes: Text[], node: Node, offset: number): number | undefined {
  let before = 0;
  for (const text of nodes) {
    if (text === node) {
      return before + offset;
    }
    before += text.length;
  }
  return undefined;
}

/** A DOM range over the passage's text from offset `start` to `end`. */
function rangeOf(nodes: Text[], [start, end]: Span): Range | undefined {
  const range = document.createRange();
  let before = 0;
  let started = false;
  for (const text of nodes) {
    if (!started && start <= before + text.length) {
      range.setStart(text, start - before);
      started = true;
    }
    if (started && end <= before + text.length) {
      range.setEnd(text, end - before);
      return range;
    }
    before += text.length;
  }
  return undefined;
}

/** The browser's key of a part's highlights. */
function keyOf(attemptId: number, sectionId: number): string {
  return `test-highlights:${attemptId}:${sectionId}`;
}

/** A part's highlights, read from this browser's storage. */
function storedSpans(key: string): Span[] {
  const stored = localStorage.getItem(key);
  try {
    const parsed: unknown = stored === null ? [] : JSON.parse(stored);
    return Array.isArray(parsed) ? parsed.filter(isSpan) : [];
  } catch (error) {
    console.warn("Ignoring unreadable highlights", key, error);
    return [];
  }
}

/** Whether a stored value is a span. */
function isSpan(value: unknown): value is Span {
  return (
    Array.isArray(value) &&
    value.length === 2 &&
    typeof value[0] === "number" &&
    typeof value[1] === "number"
  );
}

/**
 * What a selection change means for the remembered selection: its span
 * when text inside the passage is selected, `undefined` when the selection
 * is an empty point inside it (a tap on the passage), and `"keep"` when it
 * moved outside (a tap on the button, which may clear it on a phone).
 */
function selectedSpan(container: Node): Span | undefined | "keep" {
  const selection = document.getSelection();
  const range = selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : undefined;
  if (range === undefined || !container.contains(range.commonAncestorContainer)) {
    return "keep";
  }
  if (range.collapsed) {
    return undefined;
  }
  const nodes = textNodes(container);
  const start = offsetOf(nodes, range.startContainer, range.startOffset);
  const end = offsetOf(nodes, range.endContainer, range.endOffset);
  return start === undefined || end === undefined || start >= end ? undefined : [start, end];
}

/**
 * The highlights of one part's passage (`container`): whether text is
 * selected in it, "highlight the selection" and "clear the highlights".
 * The selection is remembered until another one is made in the passage,
 * so a tap on the button, which may clear it on a phone, still works.
 */
export function useHighlights(
  container: RefObject<HTMLElement | null>,
  attemptId: number,
  sectionId: number,
) {
  const key = keyOf(attemptId, sectionId);
  const [spans, setSpans] = useState(() => storedSpans(key));
  const [selected, setSelected] = useState<Span | undefined>(undefined);
  useEffect(() => {
    const element = container.current;
    if (!SUPPORTED || element === null) {
      return undefined;
    }
    const ranges = spans.map((span) => rangeOf(textNodes(element), span));
    CSS.highlights.set(
      HIGHLIGHT_NAME,
      new Highlight(...ranges.filter((range) => range !== undefined)),
    );
    return () => {
      CSS.highlights.delete(HIGHLIGHT_NAME);
    };
  }, [container, spans]);
  useEffect(() => {
    const listener = () => {
      const span = container.current ? selectedSpan(container.current) : "keep";
      if (span !== "keep") {
        setSelected(span);
      }
    };
    document.addEventListener("selectionchange", listener);
    return () => document.removeEventListener("selectionchange", listener);
  }, [container]);
  const save = useCallback(
    (next: Span[]) => {
      localStorage.setItem(key, JSON.stringify(next));
      setSpans(next);
    },
    [key],
  );
  return {
    supported: SUPPORTED,
    canHighlight: selected !== undefined,
    count: spans.length,
    highlight: () => {
      if (selected !== undefined) {
        setSelected(undefined);
        save([...spans, selected]);
        document.getSelection()?.removeAllRanges();
      }
    },
    clear: () => save([]),
  };
}
