/**
 * What the editor adds: an empty section of each stimulus kind, an empty
 * item of each type it edits, the letters of new options, and moving an
 * entry of a list. An empty key is saved as it is; the server lists it
 * among the problems until it is filled.
 */
import type {
  ChoiceOption,
  Item,
  PoolOption,
  Recording,
  SectionContent,
  Skill,
  Stimulus,
} from "../api/generated/api.ts";

/** The stimulus kinds a new section may have. */
export const STIMULUS_KINDS = [
  "passage_text",
  "gapped_text",
  "audio_asset",
  "image_set",
  "matching_pool",
] as const satisfies readonly Stimulus["kind"][];

/**
 * The item types a teacher may add. A drawing is not among them: its key
 * is a set of zones on the picture, changed only by export and import.
 */
const ADDABLE_TYPES = [
  "single_choice",
  "gap_fill",
  "matching",
  "key_word_transformation",
  "open_writing",
  "colour_task",
  "mark_toggle",
] as const satisfies readonly Item["item_type"][];

/** An item type a teacher may add. */
export type AddableType = (typeof ADDABLE_TYPES)[number];

/** The types a new item of a section over `stimulus` may have: matching needs a pool. */
export function typesFor(stimulus: Stimulus): AddableType[] {
  return ADDABLE_TYPES.filter((type) => type !== "matching" || stimulus.kind === "matching_pool");
}

/** The item of type `T`. */
export type ItemOf<T extends Item["item_type"]> = Extract<Item, { item_type: T }>;

/**
 * Whether `text` is a colour the server takes: a lower-case CSS name or
 * `#` with 3 or 6 hex digits. Only such a text reaches a swatch's style.
 */
export function isColour(text: string): boolean {
  return /^#([\da-f]{3}|[\da-f]{6})$/i.test(text) || /^[a-z]+$/.test(text);
}

/** A recording with no file yet: locked, one play (a Cambridge file holds both hearings). */
export function recording(): Recording {
  return { asset_id: "", preview_asset_id: null, plays: 1, locked: true };
}

/** An empty stimulus of `kind`. */
function emptyStimulus(kind: Stimulus["kind"]): Stimulus {
  switch (kind) {
    case "passage_text":
    case "gapped_text":
      return { kind, text: "", images: [] };
    case "audio_asset":
      return { kind, ...recording(), images: [] };
    case "image_set":
      return { kind, asset_ids: [] };
    case "matching_pool":
      return { kind, text: "", options: [], each_option_once: false, images: [], audio: null };
  }
}

/** A new section titled `title` of `skill` over an empty stimulus of `kind`. */
export function newSection(title: string, skill: Skill, kind: Stimulus["kind"]): SectionContent {
  return { title, skill, reported_skill: null, stimulus: emptyStimulus(kind) };
}

/**
 * A new item of `type`, its key still empty. A key word transformation's
 * word limits of 0 are filled from the exam's level when it is read.
 */
export function newItem(type: AddableType): Item {
  switch (type) {
    case "single_choice":
      return {
        item_type: type,
        prompt: "",
        image: null,
        options: ["A", "B", "C"].map((key) => ({ kind: "text", key, text: "" })),
        correct: "",
        shuffle_options: true,
        points: 1,
      };
    case "gap_fill":
      return {
        item_type: type,
        prompt: "",
        image: null,
        accepted: [""],
        accepted_variants: [],
        rejected: [],
        stem_word: null,
        max_words: null,
        numeric: false,
        partial: [],
        partial_points: null,
        review_unmatched: false,
        points: 1,
      };
    case "matching":
      return { item_type: type, prompt: "", correct: "", points: 1 };
    default:
      return newOtherItem(type);
  }
}

/** A new item of one of the types without options or gaps. */
function newOtherItem(type: Exclude<AddableType, "single_choice" | "gap_fill" | "matching">): Item {
  switch (type) {
    case "key_word_transformation":
      return {
        item_type: type,
        prompt: "",
        key_word: "",
        gapped_sentence: "",
        before_gap: "",
        after_gap: "",
        answers: [{ part_a: [""], part_b: [""] }],
        min_words: 0,
        max_words: 0,
        points: 2,
      };
    case "open_writing":
      return {
        item_type: type,
        prompt: "",
        bullet_points: [],
        word_min: 0,
        grade_mode: "manual",
        optional: false,
        rubric: "",
        points: 5,
      };
    case "colour_task":
      return {
        item_type: type,
        prompt: "",
        asset_id: "",
        palette: ["blue", "green", "red", "brown"],
        key: "",
        points: 5,
      };
    case "mark_toggle":
      return { item_type: type, prompt: "", image: null, correct: false };
  }
}

/** A new text option of a single choice, lettered `key`. */
export function textOption(key: string): ChoiceOption {
  return { kind: "text", key, text: "" };
}

/** A new picture option of a single choice, lettered `key`. */
export function pictureOption(key: string): ChoiceOption {
  return { kind: "image", key, asset_id: "", alt: null };
}

/** A new option of a matching pool, lettered `key`. */
export function poolOption(key: string): PoolOption {
  return { key, text: "", image: null };
}

/**
 * The letter of a new option: the one after the last letter in use, so the
 * keys items already name never move.
 */
export function nextKey(options: readonly (ChoiceOption | PoolOption)[]): string {
  const codes = options.map((option) => option.key.codePointAt(0) ?? 64);
  return String.fromCodePoint(Math.max(64, ...codes) + 1);
}

/** `list` with the entry at `index` moved by `step` (−1 up, +1 down). */
export function moved<T>(list: readonly T[], index: number, step: number): T[] {
  const target = index + step;
  const entry = list[index];
  if (entry === undefined || target < 0 || target >= list.length) {
    return [...list];
  }
  const rest = list.filter((_, at) => at !== index);
  return [...rest.slice(0, target), entry, ...rest.slice(target)];
}

/** `list` with entry `index` replaced by `entry`. */
export function replaced<T>(list: readonly T[], index: number, entry: T): T[] {
  return list.map((old, at) => (at === index ? entry : old));
}

/** `list` without entry `index`. */
export function without<T>(list: readonly T[], index: number): T[] {
  return list.filter((_, at) => at !== index);
}
