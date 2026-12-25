import { useMemo } from "react";
import type { ScreenSquare } from "./PartStrip.tsx";
import { type ScreenPart, screenCodes, screensOf, withoutRepeat } from "./screens.ts";

/** What the screens and their squares need of a part. */
type NavPart = ScreenPart & { items: { id: number }[] };

/** The screens of a test, and the one that shows the current part. */
export interface Screens<Part> {
  /** A square per screen, for the strip of parts. */
  squares: ScreenSquare[];
  /** Index of the screen shown. */
  shown: number;
  /** Index of the last screen. */
  last: number;
  /** The parts of the screen shown; a part repeating the text before it has only its own words. */
  parts: Part[];
  /** The index of the first part of a screen. */
  firstPart: (screen: number) => number;
}

/**
 * The screens of a test (`screens.ts`) and the one showing part `current`,
 * for the student's runner and the teacher's preview: both show a screen
 * at a time under the same strip of parts.
 */
export function useScreens<Part extends NavPart>(sections: Part[], current: number): Screens<Part> {
  const screens = useMemo(() => screensOf(sections), [sections]);
  const codes = useMemo(() => screenCodes(sections, screens), [sections, screens]);
  const shown = screens.findIndex((screen) => screen.includes(current));
  const own = (screens[shown] ?? []).flatMap((index) => sections[index] ?? []);
  const [first] = own;
  const parts = own.map((part, order) =>
    order === 0 || first === undefined ? part : withoutRepeat(first, part),
  );
  const squares = screens.map((screen, index) => ({
    index,
    code: codes[index] ?? "",
    sections: screen.flatMap((part) => sections[part] ?? []),
  }));
  return {
    squares,
    shown,
    last: screens.length - 1,
    parts,
    firstPart: (screen) => screens[screen]?.[0] ?? 0,
  };
}
