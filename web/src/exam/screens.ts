/**
 * The screens of a test and their short names, for the student's runner
 * and the teacher's preview alike. A screen is one
 * part, or a part and the next one when the next prints the same text
 * again for a second task (Movers Reading & Writing Part 3: the story
 * with gaps, then "Now choose the best name for the story" over the same
 * story): the second task goes under the text instead of repeating it.
 */
import type { Stimulus, StudentSection } from "../api/generated/api.ts";

/**
 * What the screens need of a part: a student's part (`StudentSection`)
 * and the teacher's (`Section`, with keys) both have it.
 */
export type ScreenPart = Pick<StudentSection, "paper" | "title" | "skill" | "stimulus">;

/** Fewest characters of shared text that make a part a repeat of the one before. */
const SHARED_TEXT = 200;

/** Shortest paragraph compared: shorter ones (a title) say too little. */
const PARAGRAPH = 40;

/** The text of a stimulus that has one; recordings have none. */
function textOf(stimulus: Stimulus): string {
  switch (stimulus.kind) {
    case "passage_text":
    case "gapped_text":
      return stimulus.text;
    case "matching_pool":
      return stimulus.audio ? "" : (stimulus.text ?? "");
    default:
      return "";
  }
}

/** Text reduced to its words: no gap numbers, dots or punctuation, one case. */
function wordsOf(text: string): string {
  return text
    .toLowerCase()
    .replaceAll(/\((?:\d+|example)\)/gu, " ")
    .replaceAll(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

/** The paragraphs of a text (split at empty lines). */
function paragraphsOf(text: string): string[] {
  return text.split(/\n\s*\n/u);
}

/** Whether a paragraph's words appear in the words of `text`. */
function repeated(paragraph: string, text: string): boolean {
  const words = wordsOf(paragraph);
  return words.length >= PARAGRAPH && text.includes(words);
}

/**
 * Whether `after` prints the text of `before` again: of its long
 * paragraphs, at least half (and 200 characters) are in `before`'s text.
 */
function repeatsText(before: ScreenPart, after: ScreenPart): boolean {
  const earlier = wordsOf(textOf(before.stimulus));
  const own = textOf(after.stimulus);
  if (before.paper !== after.paper || earlier === "" || own === "") {
    return false;
  }
  const long = paragraphsOf(own).filter((paragraph) => wordsOf(paragraph).length >= PARAGRAPH);
  const shared = long.filter((paragraph) => repeated(paragraph, earlier));
  const sharedLength = shared.reduce((sum, paragraph) => sum + paragraph.length, 0);
  return shared.length * 2 >= long.length && sharedLength >= SHARED_TEXT;
}

/** The parts each screen shows, by index: consecutive, a repeat joined to the part before. */
export function screensOf(sections: ScreenPart[]): number[][] {
  const screens: number[][] = [];
  sections.forEach((section, index) => {
    const last = screens.at(-1);
    const before = sections[index - 1];
    if (last !== undefined && before !== undefined && repeatsText(before, section)) {
      last.push(index);
    } else {
      screens.push([index]);
    }
  });
  return screens;
}

/**
 * A part that repeats the text before it, with only its own words left
 * (its instructions): every paragraph found in the text before goes, a
 * short one too (a line quoted from the story), its pictures and
 * questions stay.
 */
export function withoutRepeat<Part extends ScreenPart>(before: ScreenPart, after: Part): Part {
  const earlier = wordsOf(textOf(before.stimulus));
  const own = paragraphsOf(textOf(after.stimulus))
    .filter((paragraph) => {
      const words = wordsOf(paragraph);
      return words !== "" && !earlier.includes(words);
    })
    .join("\n\n");
  const images = "images" in after.stimulus ? after.stimulus.images : undefined;
  return { ...after, stimulus: { kind: "passage_text", text: own, images } };
}

/** Prefixes of the short names, by the start of a part's title. */
const TITLE_PREFIXES: [RegExp, string][] = [
  [/^reading\s*(?:&|and)\s*writing/iu, "RW"],
  [/^reading\s*(?:&|and)\s*use of english/iu, "RUE"],
  [/^reading/iu, "R"],
  [/^writing/iu, "W"],
  [/^listening/iu, "L"],
];

/** Prefixes of the short names by skill, for a title that names none. */
const SKILL_PREFIXES: Record<StudentSection["skill"], string> = {
  reading: "R",
  writing: "W",
  listening: "L",
};

/** A screen's short name before duplicates are told apart: prefix and part number. */
function baseCode(section: ScreenPart, placeInPaper: number): string {
  const prefix =
    TITLE_PREFIXES.find(([pattern]) => pattern.test(section.title))?.[1] ??
    SKILL_PREFIXES[section.skill];
  const number = /\bpart\s+(\d+)/iu.exec(section.title)?.[1] ?? String(placeInPaper);
  return `${prefix}${number}`;
}

/**
 * The short name of each screen, as the strip of parts shows it: "L1",
 * "RW3", "R5" from the paper and the part number in its title (without
 * one, its place in the paper). Screens of one part in a row are told
 * apart: "R1.1", "R1.2".
 */
export function screenCodes(sections: ScreenPart[], screens: number[][]): string[] {
  let paper: StudentSection["paper"] | undefined;
  let place = 0;
  const bases = screens.map((screen) => {
    const section = sections[screen[0] ?? 0];
    if (section === undefined) {
      return "";
    }
    place = section.paper === paper ? place + 1 : 1;
    paper = section.paper;
    return baseCode(section, place);
  });
  return bases.map((base, index) => {
    const repeats = bases.filter((other) => other === base).length;
    if (repeats === 1) {
      return base;
    }
    const before = bases.slice(0, index).filter((other) => other === base).length;
    return `${base}.${before + 1}`;
  });
}
