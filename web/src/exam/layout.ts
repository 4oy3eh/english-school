import type { PublicItem, Stimulus } from "../api/generated/api.ts";

/**
 * How a section is laid out:
 * - `flow`: the stimulus, then the questions, in one column;
 * - `stage`: one picture the questions are about (Movers Listening Part 1),
 *   large beside the questions, on a phone fixed at the top;
 * - `pool`: the options the questions share (a word box) beside the
 *   questions, on a phone fixed at the foot;
 * - `aside`: the pictures of a writing task beside it, on a phone small at
 *   the top.
 */
export type Layout =
  | { kind: "flow" }
  | { kind: "stage"; picture: string }
  | { kind: "pool" }
  | { kind: "aside"; pictures: string[] };

/**
 * Longest option text a pool beside the questions takes: words and short
 * sentences fit a side column, a pool of whole texts (B1 Reading Part 2)
 * stays above the questions.
 */
const SIDE_POOL_TEXT = 120;

/** The pictures a stimulus shows (not those of its pool's options). */
function picturesOf(stimulus: Stimulus): string[] {
  switch (stimulus.kind) {
    case "image_set":
      return stimulus.asset_ids;
    case "passage_text":
    case "gapped_text":
    case "audio_asset":
    case "matching_pool":
      return stimulus.images ?? [];
  }
}

/** The stimulus without its own pictures, which the layout shows elsewhere. */
export function withoutPictures(stimulus: Stimulus): Stimulus {
  return stimulus.kind === "image_set"
    ? { ...stimulus, asset_ids: [] }
    : { ...stimulus, images: [] };
}

/** Whether a question shows a picture of its own. */
function hasPicture(item: PublicItem): boolean {
  switch (item.item_type) {
    case "single_choice":
      return Boolean(item.image) || item.options.some((option) => option.kind === "image");
    case "gap_fill":
      return Boolean(item.image);
    case "colour_task":
    case "drawing":
      return true;
    default:
      return false;
  }
}

/** The layout of a section with this stimulus and these questions. */
export function layoutOf(stimulus: Stimulus, items: PublicItem[]): Layout {
  const pictures = picturesOf(stimulus);
  if (items.length === 0) {
    return { kind: "flow" };
  }
  if (pictures.length > 0 && items.every((item) => item.item_type === "open_writing")) {
    return { kind: "aside", pictures };
  }
  if (
    stimulus.kind === "matching_pool" &&
    stimulus.options.every((option) => option.text.length <= SIDE_POOL_TEXT) &&
    items.some((item) => item.item_type === "matching")
  ) {
    return { kind: "pool" };
  }
  const [picture] = pictures;
  if (
    picture !== undefined &&
    pictures.length === 1 &&
    (stimulus.kind === "audio_asset" || stimulus.kind === "image_set") &&
    !items.some(hasPicture)
  ) {
    return { kind: "stage", picture };
  }
  return { kind: "flow" };
}

/**
 * How many questions chose each pool letter ("Rule icy": a word chosen
 * once is struck through once, twice twice).
 */
export function usesOf(answers: string[]): ReadonlyMap<string, number> {
  const uses = new Map<string, number>();
  for (const answer of answers) {
    if (answer !== "") {
      uses.set(answer, (uses.get(answer) ?? 0) + 1);
    }
  }
  return uses;
}
