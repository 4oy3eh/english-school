import type { PublicItem, Stimulus } from "../api/generated/api.ts";

/**
 * How a section is laid out:
 * - `flow`: the stimulus, then the questions, in one column;
 * - `stage`: one picture the questions are answered from (Movers Listening
 *   Part 1: which person is Sam?), large beside the questions, on a phone
 *   fixed at the top;
 * - `banner`: one picture that only illustrates the questions (Movers
 *   Listening Part 2, a form), once at the top at the part's full width;
 * - `pool`: the options the questions share (a word box, a box of
 *   pictures A–H) beside the questions, on a phone fixed at the foot;
 * - `writing`: the one picture of a writing task, as large as a `stage`
 *   picture beside the task; on a phone at full width above it (not fixed:
 *   the keyboard needs the room);
 * - `story`: the pictures of a writing task (A2 Key Writing Part 7), in a
 *   row of equal pictures above it, one under another on a phone.
 */
export type Layout =
  | { kind: "flow" }
  | { kind: "stage"; picture: string }
  | { kind: "banner"; picture: string }
  | { kind: "pool" }
  | { kind: "writing"; picture: string }
  | { kind: "story"; pictures: string[] };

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

/**
 * Whether a question chooses one of the pool's options: a matching
 * question, or a single choice whose options are the pool's letters
 * (Movers Listening Part 3: a person's picture, then A–H).
 */
export function choosesFromPool(item: PublicItem, poolKeys: readonly string[]): boolean {
  return (
    item.item_type === "matching" ||
    (item.item_type === "single_choice" &&
      item.options.length > 0 &&
      item.options.every((option) => option.kind === "text" && poolKeys.includes(option.key)))
  );
}

/** Whether a section's pool of short options goes beside the questions that choose from it. */
function poolBeside(stimulus: Stimulus, items: PublicItem[]): boolean {
  if (stimulus.kind !== "matching_pool") {
    return false;
  }
  const keys = stimulus.options.map((option) => option.key);
  return (
    stimulus.options.every((option) => option.text.length <= SIDE_POOL_TEXT) &&
    items.some((item) => choosesFromPool(item, keys))
  );
}

/**
 * The layout of a section's one picture: beside the questions when they
 * are choices answered from it (`stage`), else once at the top (`banner`);
 * none when its questions have pictures of their own.
 */
function pictureLayout(stimulus: Stimulus, items: PublicItem[]): Layout | undefined {
  const pictures = picturesOf(stimulus);
  const [picture] = pictures;
  if (
    picture === undefined ||
    pictures.length > 1 ||
    (stimulus.kind !== "audio_asset" && stimulus.kind !== "image_set") ||
    items.some(hasPicture)
  ) {
    return undefined;
  }
  return items.every((item) => item.item_type === "single_choice")
    ? { kind: "stage", picture }
    : { kind: "banner", picture };
}

/** The layout of a section with this stimulus and these questions. */
export function layoutOf(stimulus: Stimulus, items: PublicItem[]): Layout {
  const pictures = picturesOf(stimulus);
  if (items.length === 0) {
    return { kind: "flow" };
  }
  if (pictures.length > 0 && items.every((item) => item.item_type === "open_writing")) {
    const [only] = pictures;
    return only !== undefined && pictures.length === 1
      ? { kind: "writing", picture: only }
      : { kind: "story", pictures };
  }
  if (poolBeside(stimulus, items)) {
    return { kind: "pool" };
  }
  return pictureLayout(stimulus, items) ?? { kind: "flow" };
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
