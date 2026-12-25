import { Plural } from "@lingui/react/macro";
import type { ReactNode } from "react";

/** The most lines drawn; more uses still say their number in words. */
const MOST_LINES = 5;

/** Distance between two lines, in the text's em. */
const LINE_GAP_EM = 0.25;

/**
 * A pool option struck through once per question that chose it ("Rule
 * icy", owner 2026-12-25): chosen once, one line; twice, two lines; three
 * times, three. Taking an answer back takes a line away. Screen readers
 * hear "chosen 2 times" instead of the lines.
 */
export function Struck({ uses, children }: { uses: number; children: ReactNode }) {
  const lines = Math.min(uses, MOST_LINES);
  return (
    <span className="relative inline-block" data-uses={uses}>
      {children}
      {Array.from({ length: lines }, (_, line) => (
        <span
          key={line}
          aria-hidden
          className="pointer-events-none absolute inset-x-0 h-0.5 bg-foreground"
          style={{ top: `calc(50% + ${(line - (lines - 1) / 2) * LINE_GAP_EM}em)` }}
        />
      ))}
      {uses > 0 ? (
        <span className="sr-only">
          {" "}
          <Plural value={uses} one="(chosen once)" other="(chosen # times)" />
        </span>
      ) : null}
    </span>
  );
}
