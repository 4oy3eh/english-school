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

/** The item types the editor has forms for. */
const EDITED_TYPES = [
  "single_choice",
  "gap_fill",
  "matching",
] as const satisfies readonly Item["item_type"][];

/** An item type with a form in the editor. */
export type EditedType = (typeof EDITED_TYPES)[number];

/** Whether the editor has a form for `item`. */
export function isEdited(item: Item): item is Extract<Item, { item_type: EditedType }> {
  return (EDITED_TYPES as readonly string[]).includes(item.item_type);
}

/** The types a new item of a section over `stimulus` may have: matching needs a pool. */
export function typesFor(stimulus: Stimulus): EditedType[] {
  return EDITED_TYPES.filter((type) => type !== "matching" || stimulus.kind === "matching_pool");
}

/** An empty stimulus of `kind`. */
function emptyStimulus(kind: Stimulus["kind"]): Stimulus {
  switch (kind) {
    case "passage_text":
    case "gapped_text":
      return { kind, text: "", images: [] };
    case "audio_asset":
      return { kind, asset_id: "", preview_asset_id: null, images: [] };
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

/** A new item of `type`, its key still empty. */
export function newItem(type: EditedType): Item {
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
        stem_word: null,
        max_words: null,
        numeric: false,
        partial: [],
        partial_points: null,
        points: 1,
      };
    case "matching":
      return { item_type: type, prompt: "", correct: "", points: 1 };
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
