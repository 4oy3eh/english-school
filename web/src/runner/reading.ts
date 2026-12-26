/**
 * Which paragraphs of a part's long text are on screen (step 3.5c). Nothing
 * runs while the student scrolls: a scroll only restarts a timer. Once the
 * page has been still for {@link SETTLE_MS}, the paragraphs in the middle
 * of the screen are measured once; if the same ones are still there
 * {@link DWELL_MS} later, they are reported. A text no taller than the
 * screen is read without scrolling and reports nothing.
 *
 * Paragraphs are counted as the `integrity-review` skill counts them in
 * the exported text: split at blank lines, or at single line breaks when
 * the text has no blank line; numbered from 0. The passage is the element
 * marked `data-passage` (`Stimulus.tsx`, `GappedText.tsx`); a gap in it
 * counts as one character, as its marker does in the text. No element is
 * added around a paragraph, so the highlights' offsets stay as they are.
 */
import { type RefObject, useEffect, useRef } from "react";

/** How long the page stays still before the paragraphs are measured. */
const SETTLE_MS = 1500;

/** How long the same paragraphs stay on screen before they count. */
const DWELL_MS = 2000;

/** The middle of the screen a paragraph must reach: from 20 % to 80 % of its height. */
const MIDDLE_FROM = 0.2;

/** The end of the middle of the screen. */
const MIDDLE_TO = 0.8;

/** The highest paragraph number the server takes. */
const MAX_PARAGRAPH = 999;

/** Whitespace as the paragraph rule counts it (the same in `review.py`). */
const SPACE = "[ \\t\\r\\n]";

/** A blank line with the whitespace around it: where paragraphs part. */
const BLANK_LINE = new RegExp(`${SPACE}*\\n${SPACE}*\\n${SPACE}*`, "gu");

/** A line break with the whitespace around it: where they part without blank lines. */
const LINE_BREAK = new RegExp(`${SPACE}*\\n${SPACE}*`, "gu");

/** Anything but whitespace. */
const NOT_SPACE = /[^ \t\r\n]/u;

/** Whitespace at the end of a text. */
const TRAILING_SPACE = /[ \t\r\n]+$/u;

/** Stands for a gap in the passage's text: one character that is not whitespace. */
const GAP_MARK = "#";

/** The first and the last paragraph on screen, from 0. */
export interface ParagraphRange {
  /** The first paragraph. */
  from: number;
  /** The last paragraph. */
  to: number;
}

/** A paragraph as offsets into the text: its start and its end (exclusive). */
type Span = readonly [number, number];

/**
 * The paragraphs of `text` as offsets: split at blank lines, or at line
 * breaks when the text (its outer whitespace aside) has no blank line.
 */
export function paragraphSpans(text: string): Span[] {
  const start = text.search(NOT_SPACE);
  if (start < 0) {
    return [];
  }
  const inner = text.slice(start).replace(TRAILING_SPACE, "");
  const parting = inner.search(BLANK_LINE) >= 0 ? BLANK_LINE : LINE_BREAK;
  const spans: Span[] = [];
  let from = 0;
  for (const match of inner.matchAll(parting)) {
    spans.push([start + from, start + match.index]);
    from = match.index + match[0].length;
  }
  spans.push([start + from, start + inner.length]);
  return spans;
}

/** A piece of the passage: a text node, or a gap counted as one character. */
interface Piece {
  /** The node. */
  node: Node;
  /** Its offset in the passage's text. */
  start: number;
  /** Its length there. */
  length: number;
}

/** Whether `node` is a gap of the passage (`data-gap`). */
function isGap(node: Node): boolean {
  return node instanceof Element && node.matches("[data-gap]");
}

/**
 * The passage's text, a gap as {@link GAP_MARK}, and the pieces it is made
 * of; what is inside a gap (its answer, which changes) is left out.
 */
function passageText(passage: Element): { text: string; pieces: Piece[] } {
  const show = NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT;
  const walker = document.createTreeWalker(passage, show, {
    acceptNode: (node) =>
      !isGap(node) && node.parentElement?.closest("[data-gap]")
        ? NodeFilter.FILTER_REJECT
        : NodeFilter.FILTER_ACCEPT,
  });
  const pieces: Piece[] = [];
  let text = "";
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const own = node instanceof Text ? node.data : isGap(node) ? GAP_MARK : "";
    if (own !== "") {
      pieces.push({ node, start: text.length, length: own.length });
      text += own;
    }
  }
  return { text, pieces };
}

/** A DOM range over the passage's text from offset `start` to `end`. */
function rangeOf(pieces: Piece[], [start, end]: Span): Range | undefined {
  const first = pieces.find((piece) => start < piece.start + piece.length);
  const last = pieces.findLast((piece) => end > piece.start);
  if (first === undefined || last === undefined) {
    return undefined;
  }
  const range = document.createRange();
  if (first.node instanceof Text) {
    range.setStart(first.node, start - first.start);
  } else {
    range.setStartBefore(first.node);
  }
  if (last.node instanceof Text) {
    range.setEnd(last.node, end - last.start);
  } else {
    range.setEndAfter(last.node);
  }
  return range;
}

/**
 * The paragraphs of `passage` in the middle of the screen: `null` when
 * none is, `undefined` when the passage is no taller than the screen.
 */
function paragraphsInView(passage: Element): ParagraphRange | null | undefined {
  const height = window.innerHeight;
  if (passage.getBoundingClientRect().height <= height) {
    return undefined;
  }
  const { text, pieces } = passageText(passage);
  const [top, bottom] = [height * MIDDLE_FROM, height * MIDDLE_TO];
  const seen = paragraphSpans(text).flatMap((span, index) => {
    const box = rangeOf(pieces, span)?.getBoundingClientRect();
    return box !== undefined && box.bottom > top && box.top < bottom ? [index] : [];
  });
  const [from, to] = [seen[0], seen.at(-1)];
  return from === undefined || to === undefined || to > MAX_PARAGRAPH ? null : { from, to };
}

/** Whether two measurements are the same paragraphs. */
function same(one: ParagraphRange | null | undefined, other: ParagraphRange | null): boolean {
  return one === other || (one?.from === other?.from && one?.to === other?.to);
}

/**
 * Watches which paragraphs of the long text in `container` stay on screen
 * and calls `onRead` with them and the page's clock when the scrolling
 * stopped, or with `null` when the text left the middle of the screen (and
 * when the part goes away).
 */
export function useReading(
  container: RefObject<HTMLElement | null>,
  onRead: (range: ParagraphRange | null, pageMs: number) => void,
): void {
  const report = useRef(onRead);
  useEffect(() => {
    report.current = onRead;
  });
  useEffect(() => {
    let settle: ReturnType<typeof setTimeout> | undefined;
    let dwell: ReturnType<typeof setTimeout> | undefined;
    let stoppedAt = 0;
    const measure = () => {
      const passage = container.current?.querySelector("[data-passage]");
      return passage ? paragraphsInView(passage) : undefined;
    };
    const settled = () => {
      const seen = measure();
      if (seen === null) {
        report.current(null, stoppedAt);
      } else if (seen !== undefined) {
        dwell = setTimeout(() => {
          if (same(measure(), seen)) {
            report.current(seen, stoppedAt);
          }
        }, DWELL_MS);
      }
    };
    const scrolled = () => {
      stoppedAt = Math.round(performance.now());
      clearTimeout(settle);
      clearTimeout(dwell);
      settle = setTimeout(settled, SETTLE_MS);
    };
    window.addEventListener("scroll", scrolled, { passive: true });
    return () => {
      window.removeEventListener("scroll", scrolled);
      clearTimeout(settle);
      clearTimeout(dwell);
      report.current(null, Math.round(performance.now()));
    };
  }, [container]);
}
