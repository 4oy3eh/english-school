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

/**
 * A small exam with every stimulus kind the old papers use most, and one
 * item type the platform does not show yet.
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
          rubric: "…",
        },
      ],
    },
  ],
};

/** Writes the exam and its `assets` folder into `dir`; returns the JSON file. */
export function writeExam(dir: string): string {
  const assets = path.join(dir, "assets");
  mkdirSync(assets, { recursive: true });
  writeFileSync(path.join(assets, "sign.png"), SIGN_PNG);
  writeFileSync(path.join(assets, "talk.mp3"), RECORDING);
  const file = path.join(dir, "exam.json");
  writeFileSync(file, JSON.stringify(EXAM));
  return file;
}
