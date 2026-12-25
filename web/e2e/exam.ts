// The made-up exam of the Rust tests (crates/server/tests/exam_fixture),
// written at run time: the Cambridge papers are never committed.
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { crc32, deflateSync } from "node:zlib";

/** The exam's title: the `h1` of its preview and of a lesson on it. */
export const EXAM_TITLE = "Made-up A2 test";

/**
 * A second exam, left a draft for the bank's tests (filters, minutes,
 * delete): the same sections at B1, with a year in its title.
 */
export const DRAFT_TITLE = "Made-up B1 test 2021";

/** A 1×1 grey PNG, so the picture of the sign is a real image. */
export const SIGN_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==",
  "base64",
);

/** A PNG chunk: length, type, data and the CRC of type and data. */
function pngChunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const check = Buffer.alloc(4);
  check.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, check]);
}

/**
 * A white 320 × 240 grey PNG with a black frame: the picture to colour and
 * to draw on, large enough to draw on (a 1 × 1 one would show as a dot).
 */
export function scenePng(): Buffer {
  const [width, height, frame] = [320, 240, 4];
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 0, 0, 0, 0], 8); // 8-bit grey, no interlace
  const rows = Array.from({ length: height }, (_, y) =>
    Buffer.from([
      0, // no filter
      ...Array.from({ length: width }, (_, x) =>
        x < frame || y < frame || x >= width - frame || y >= height - frame ? 0 : 255,
      ),
    ]),
  );
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk("IHDR", header),
    pngChunk("IDAT", deflateSync(Buffer.concat(rows))),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

/** Bytes of the made-up recording; any content will do. */
export const RECORDING = Buffer.from("not really an mp3, but served like one");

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

/**
 * Writes the exam and its `assets` folder into `dir`; returns the JSON
 * file. With `draft`, the B1 exam of {@link DRAFT_TITLE} instead.
 */
export function writeExam(dir: string, draft = false): string {
  const assets = path.join(dir, "assets");
  mkdirSync(assets, { recursive: true });
  writeFileSync(path.join(assets, "sign.png"), SIGN_PNG);
  writeFileSync(path.join(assets, "scene.png"), scenePng());
  writeFileSync(path.join(assets, "talk.mp3"), RECORDING);
  writeFileSync(path.join(assets, "part4.mp3"), RECORDING);
  const file = path.join(dir, draft ? "draft.json" : "exam.json");
  const exam = draft
    ? { ...EXAM, id: "made-up-b1", title: DRAFT_TITLE, level: "B1_PRELIMINARY" }
    : EXAM;
  writeFileSync(file, JSON.stringify(exam));
  return file;
}
