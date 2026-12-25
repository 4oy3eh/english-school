// A made-up A1 Movers exam for the runner's layouts: a picture beside the
// questions, a picture over a form with gaps inside its lines, a pool of
// pictures beside the questions, a word pool, gaps chosen and typed inside
// a text, a second task over the same story, a picture beside a writing
// task, and a story to write from three pictures. Written at run time like
// the A2 one (exam.ts).
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { RECORDING, SIGN_PNG, scenePng } from "./exam.ts";

/** The exam's title. */
export const MOVERS_TITLE = "Made-up Movers test";

/** The story of Reading & Writing Part 3, with its gaps written by `gap`. */
function story(gap: (number: number) => string): string {
  return [
    `Lily's dad works at the ${gap(1)} every day. Last Friday he phoned and said, 'The trains are late tonight. Ask Grandma to sing you a song.'`,
    `'Oh no!' said Lily. 'Grandma can't ${gap(2)}!' The children found an old book with big funny pictures and read it together instead.`,
  ].join("\n\n");
}

/** The letters of Listening Part 3's pool: eight pictures, as in the real part. */
const LETTERS = "ABCDEFGH";

/** Single-choice options of the given words, lettered A, B, C. */
function options(...words: string[]) {
  return words.map((text, place) => ({
    kind: "text",
    key: String.fromCodePoint(0x41 + place),
    text,
  }));
}

/**
 * The Listening paper: a picture to find people in, a form with gaps in its
 * lines, then a pool of pictures each person's picture is matched with.
 */
const LISTENING = [
  {
    id: "l1",
    title: "Listening Part 1",
    skill: "listening",
    stimulus: { kind: "audio_asset", asset_id: "movers.mp3", images: ["scene.png"] },
    items: [
      {
        item_type: "single_choice",
        id: "l1-q1",
        prompt: "Which person is Sam?",
        options: options("A", "B", "C"),
        correct: "B",
      },
      {
        item_type: "single_choice",
        id: "l1-q2",
        prompt: "Which person is Kim?",
        options: options("A", "B", "C"),
        correct: "C",
      },
    ],
  },
  {
    id: "l2",
    title: "Listening Part 2",
    skill: "listening",
    stimulus: { kind: "audio_asset", asset_id: "movers.mp3", images: ["farm.png"] },
    items: [
      {
        item_type: "gap_fill",
        id: "l2-q1",
        prompt: "Name of farm: Sunny ___",
        accepted: ["Hills"],
      },
      { item_type: "gap_fill", id: "l2-q2", prompt: "Number of horses: ___", accepted: ["12"] },
    ],
  },
  {
    id: "l3",
    title: "Listening Part 3",
    skill: "listening",
    stimulus: {
      kind: "matching_pool",
      text: "Which is each person's pet?",
      options: [...LETTERS].map((key) => ({ key, text: "", image: "scene.png" })),
    },
    items: [
      {
        item_type: "single_choice",
        id: "l3-q1",
        prompt: "her cousin",
        image: "scene.png",
        options: options(...LETTERS),
        correct: "A",
      },
    ],
  },
];

/** Reading & Writing Part 3: the story with a word box, then a second task over it. */
const STORY_PARTS = [
  {
    id: "rw3",
    title: "Reading & Writing Part 3",
    skill: "reading",
    stimulus: {
      kind: "matching_pool",
      text: `Read the story. Choose a word from the box.\n\n${story((number) => `(${number}) .........`)}`,
      each_option_once: true,
      options: [
        { key: "A", text: "station", image: "sign.png" },
        { key: "B", text: "sing", image: "sign.png" },
        { key: "C", text: "sleepy", image: "sign.png" },
      ],
    },
    items: [
      { item_type: "matching", id: "rw3-q1", prompt: "Gap 1", correct: "A" },
      { item_type: "matching", id: "rw3-q2", prompt: "Gap 2", correct: "B" },
    ],
  },
  {
    id: "rw3b",
    title: "Reading & Writing Part 3",
    skill: "reading",
    stimulus: {
      kind: "passage_text",
      text: `Now choose the best name for the story.\n\n${story(() => ".........")}`,
    },
    items: [
      {
        item_type: "single_choice",
        id: "rw3b-q1",
        prompt: "The best name for the story:",
        options: options("Songs at bedtime", "A day at the beach"),
        correct: "A",
      },
    ],
  },
];

/** The Reading & Writing paper. */
const READING_WRITING = [
  {
    id: "rw1",
    title: "Reading & Writing Part 1",
    skill: "reading",
    stimulus: {
      kind: "matching_pool",
      text: "Look and read. Choose the correct words.",
      each_option_once: true,
      options: [
        { key: "A", text: "a kite" },
        { key: "B", text: "a bridge" },
        { key: "C", text: "a map" },
      ],
    },
    items: [
      { item_type: "matching", id: "rw1-q1", prompt: "It flies in the wind.", correct: "A" },
      { item_type: "matching", id: "rw1-q2", prompt: "You walk over a river on it.", correct: "B" },
      { item_type: "matching", id: "rw1-q3", prompt: "It shows you the way.", correct: "C" },
    ],
  },
  ...STORY_PARTS,
  {
    id: "rw4",
    title: "Reading & Writing Part 4",
    skill: "reading",
    stimulus: {
      kind: "gapped_text",
      text: "Football\n\nMany children play football (1) ......... Sundays. A player (2) ......... need special shoes.",
    },
    items: [
      {
        item_type: "single_choice",
        id: "rw4-q1",
        prompt: "Choose the word for gap 1.",
        options: options("in", "on", "at"),
        correct: "B",
      },
      {
        item_type: "single_choice",
        id: "rw4-q2",
        prompt: "Choose the word for gap 2.",
        options: options("don't", "doesn't", "isn't"),
        correct: "B",
      },
    ],
  },
  {
    id: "rw5",
    title: "Reading & Writing Part 5",
    skill: "reading",
    stimulus: {
      kind: "gapped_text",
      text: "Read the text. Write one word in each gap.\n\nTom lives (0) ...... a farm. He gets up (1) ...... six o'clock and feeds (2) ...... animals.",
    },
    items: [
      {
        item_type: "gap_fill",
        id: "rw5-q1",
        prompt: "Gap (1): one word.",
        accepted: ["at"],
      },
      {
        item_type: "gap_fill",
        id: "rw5-q2",
        prompt: "Gap (2): one word.",
        accepted: ["the"],
      },
    ],
  },
  {
    id: "rw6",
    title: "Reading & Writing Part 6",
    skill: "writing",
    stimulus: { kind: "passage_text", text: "Look and read and write.", images: ["scene.png"] },
    items: [
      {
        item_type: "open_writing",
        id: "rw6-q1",
        prompt: "What is in the picture?",
        word_min: 1,
        rubric: "Names something in the picture.",
      },
    ],
  },
  {
    id: "rw7",
    title: "Reading & Writing Part 7",
    skill: "writing",
    stimulus: { kind: "image_set", asset_ids: ["story-1.png", "story-2.png", "story-3.png"] },
    items: [
      {
        item_type: "open_writing",
        id: "rw7-q1",
        prompt: "What happens to the boy and his kite?",
        word_min: 20,
        rubric: "Tells what happens to the boy and his kite.",
      },
    ],
  },
];

/** Writes the Movers exam and its `assets` folder into `dir`; returns the JSON file. */
export function writeMoversExam(dir: string): string {
  const assets = path.join(dir, "assets");
  mkdirSync(assets, { recursive: true });
  writeFileSync(path.join(assets, "sign.png"), SIGN_PNG);
  writeFileSync(path.join(assets, "scene.png"), scenePng());
  writeFileSync(path.join(assets, "farm.png"), scenePng());
  for (const number of [1, 2, 3]) {
    writeFileSync(path.join(assets, `story-${number}.png`), scenePng());
  }
  writeFileSync(path.join(assets, "movers.mp3"), RECORDING);
  const file = path.join(dir, "movers.json");
  const exam = {
    id: "made-up-movers",
    title: MOVERS_TITLE,
    level: "A1_MOVERS",
    status: "draft",
    sections: [...LISTENING, ...READING_WRITING],
  };
  writeFileSync(file, JSON.stringify(exam));
  return file;
}
