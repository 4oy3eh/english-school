// The made-up exam of the Rust tests (crates/server/tests/exam_fixture),
// written at run time: the Cambridge papers are never committed.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";

/** The exam's title: the `h1` of its preview and of a lesson on it. */
export const EXAM_TITLE = "Made-up A2 test";

/** A 1×1 grey PNG, so the picture of the sign is a real image. */
const SIGN_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==",
  "base64",
);

/** Bytes of the made-up recording; any content will do. */
const RECORDING = Buffer.from("not really an mp3, but served like one");

/** The sections after the lesson tests' four, as in the Rust fixture. */
const OTHER_SECTIONS = [
  {
    id: "s5",
    title: "Reading Part 5",
    skill: "reading",
    reported_skill: "use_of_english",
    stimulus: { kind: "passage_text", text: "Finish the sentences." },
    items: [
      {
        item_type: "key_word_transformation",
        id: "q5",
        prompt: "I think it is a good plan.",
        key_word: "IDEA",
        gapped_sentence: "I think ____ plan.",
        answers: [{ part_a: ["it is", "it's"], part_b: ["a good idea"] }],
      },
      {
        item_type: "gap_fill",
        id: "q6",
        prompt: "There is a lot of ___.",
        stem_word: "COMPETE",
        max_words: 1,
        accepted: ["competition"],
        partial: ["competing"],
        points: 2,
      },
    ],
  },
  {
    id: "s6",
    title: "Listening Part 4",
    skill: "listening",
    stimulus: {
      kind: "matching_pool",
      each_option_once: true,
      audio: { kind: "audio_asset", asset_id: "part4.mp3" },
      options: [
        { key: "A", text: "a sign", image: "sign.png" },
        { key: "B", text: "a song" },
        { key: "C", text: "a shop" },
      ],
    },
    items: [
      { item_type: "matching", id: "q7", prompt: "Ann talks about", correct: "A" },
      { item_type: "matching", id: "q8", prompt: "Ben talks about", correct: "C" },
    ],
  },
  {
    id: "s7",
    title: "Listening Part 5",
    skill: "listening",
    stimulus: { kind: "passage_text", text: "Listen and colour." },
    items: [
      {
        item_type: "colour_task",
        id: "q9",
        prompt: "Colour the ball.",
        asset_id: "scene.png",
        key: "The ball is red.",
      },
    ],
  },
  {
    id: "s8",
    title: "Reasoning",
    skill: "reading",
    stimulus: { kind: "passage_text", text: "Mark every pair that differs." },
    items: [
      { item_type: "mark_toggle", id: "q10", prompt: "3874 — 3847", correct: true },
      { item_type: "mark_toggle", id: "q11", prompt: "5120 — 5120", correct: false },
      {
        item_type: "drawing",
        id: "q12",
        prompt: "Draw what is missing.",
        asset_id: "scene.png",
        mode: "region",
        target: {
          mode: "region",
          zones: [{ kind: "rect", x: 0.25, y: 0.25, w: 0.5, h: 0.5 }],
        },
      },
    ],
  },
];

/**
 * A small exam with every stimulus kind and every item type. The first
 * four sections are what the lesson tests walk through; the rest show the
 * other item types and fields.
 */
const EXAM = {
  id: "made-up-a2",
  title: EXAM_TITLE,
  level: "A2_KEY",
  status: "draft",
  sections: [
    {
      id: "s1",
      title: "Reading Part 1",
      skill: "reading",
      stimulus: { kind: "image_set", asset_ids: ["sign.png"] },
      items: [
        {
          item_type: "single_choice",
          id: "q1",
          prompt: "What does the sign say?",
          options: [
            { kind: "text", key: "A", text: "Open" },
            { kind: "text", key: "B", text: "Closed" },
          ],
          correct: "B",
          shuffle_options: false,
        },
      ],
    },
    {
      id: "s2",
      title: "Reading Part 2",
      skill: "reading",
      stimulus: {
        kind: "matching_pool",
        text: "Three friends.",
        options: [
          { key: "A", text: "Ann" },
          { key: "B", text: "Ben" },
        ],
      },
      items: [{ item_type: "matching", id: "q2", prompt: "Who likes tea?", correct: "B" }],
    },
    {
      id: "s3",
      title: "Listening Part 1",
      skill: "listening",
      stimulus: { kind: "audio_asset", asset_id: "talk.mp3", plays: 1, locked: true },
      items: [
        {
          item_type: "gap_fill",
          id: "q3",
          prompt: "The shop opens on ___.",
          accepted: ["Tuesday"],
          accepted_variants: ["Tuesday"],
        },
      ],
    },
    {
      id: "s4",
      title: "Writing Part 1",
      skill: "writing",
      stimulus: { kind: "passage_text", text: "Write to a friend." },
      items: [
        {
          item_type: "open_writing",
          id: "q4",
          prompt: "Write 25 words.",
          word_min: 25,
          rubric: "Mentions the day.",
          bullet_points: ["say when", "say where"],
          optional: true,
        },
      ],
    },
    ...OTHER_SECTIONS,
  ],
};

/** Writes the exam and its `assets` folder into `dir`; returns the JSON file. */
export function writeExam(dir: string): string {
  const assets = path.join(dir, "assets");
  mkdirSync(assets, { recursive: true });
  writeFileSync(path.join(assets, "sign.png"), SIGN_PNG);
  writeFileSync(path.join(assets, "scene.png"), SIGN_PNG);
  writeFileSync(path.join(assets, "talk.mp3"), RECORDING);
  writeFileSync(path.join(assets, "part4.mp3"), RECORDING);
  const file = path.join(dir, "exam.json");
  writeFileSync(file, JSON.stringify(EXAM));
  return file;
}
