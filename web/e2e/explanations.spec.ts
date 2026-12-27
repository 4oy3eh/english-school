// The teacher's "Explanations" section (step 4.3). Drafts are asked for on
// the real server, once at desktop width: the AI's answers come from a
// provider, which the shared server has none of, so they stay "waiting".
// Marking a written draft runs against a fake `/api/explanations` (a skill
// claiming jobs on the shared server would change what `ai.spec.ts` sees).
// The server's side has its own tests (`crates/server/tests/explanations.rs`).
import { type Page, type Route, expect, test } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { storageStateOf } from "./env.ts";

/** A written draft on a matching question, as the server lists it. */
const DRAFT = {
  job_id: 41,
  ai: "done",
  model_id: "claude-test",
  error: null,
  length: "short",
  language: "en",
  texts: {
    en: "Ben says he drinks tea every morning, so B fits.",
    uk: "Бен каже, що п’є чай щоранку, тож підходить B.",
    ru: "Бен говорит, что пьёт чай каждое утро, поэтому подходит B.",
  },
  words: 10,
  exam_id: 1,
  exam_title: "Made-up A2 test",
  level: "A2_KEY",
  number: 1,
  section: {
    id: 7,
    title: "Reading Part 2",
    skill: "reading",
    paper: "reading_writing",
    reported_skill: null,
    fixed_order: false,
    stimulus: {
      kind: "matching_pool",
      text: "Three friends.",
      options: [
        { key: "A", text: "Ann", image: null },
        { key: "B", text: "Ben", image: null },
      ],
      each_option_once: false,
      images: [],
      audio: null,
    },
    items: [
      {
        id: 70,
        item: { item_type: "matching", prompt: "Who likes tea?", correct: "B", points: 1 },
      },
    ],
  },
  review: null,
};

/** The statistics before any mark. */
const NO_STATS = {
  reviewed: 0,
  satisfied: 0,
  lengths: [
    { length: "short", reviewed: 0, satisfied: 0, draft_words: null, approved_words: null },
    { length: "full", reviewed: 0, satisfied: 0, draft_words: null, approved_words: null },
  ],
  types: [],
  reasons: [],
};

/**
 * Answers `/api/explanations` with the one draft, and each mark with the
 * draft marked as the request says; the marks sent, in order.
 */
async function fakeExplanations(page: Page): Promise<unknown[]> {
  const sent: unknown[] = [];
  await page.route("**/api/explanations", (route: Route) =>
    route.fulfill({ json: { drafts: [DRAFT], stats: NO_STATS } }),
  );
  await page.route("**/api/explanations/41/review", async (route: Route) => {
    const mark = route.request().postDataJSON() as Record<string, unknown>;
    sent.push(mark);
    const approved = mark["satisfied"] === true ? DRAFT.texts : (mark["texts"] ?? null);
    await route.fulfill({
      json: {
        ...DRAFT,
        review: {
          satisfied: mark["satisfied"],
          reason: mark["reason"] ?? null,
          comment: mark["comment"] ?? null,
          approved,
        },
      },
    });
  });
  return sent;
}

test.describe("teacher", () => {
  test.use({ storageState: storageStateOf("teacher") });

  test("asks the AI for drafts on random questions of the published exams", async ({
    page,
    viewport,
  }) => {
    test.skip((viewport?.width ?? 0) < 1024, "Asks the shared server once, at desktop width");
    await page.goto("/teacher/explanations");
    await expect(page.getByRole("heading", { level: 1, name: "Explanations" })).toBeVisible();
    await page.getByRole("button", { name: "Ask for drafts on 10 random questions" }).click();
    // Only Reading and Use of English without pictures, from published exams:
    // the made-up ones and the copies other tests publish, drawn at random.
    await expect(page.getByText("Waiting for the AI to write it.").first()).toBeVisible();
    await expect(
      page
        .getByRole("heading", { level: 3, name: /^Made-up .+, .+ Part \d+, question \d+$/ })
        .first(),
    ).toBeVisible();
  });

  test("approves a draft in one click and corrects it after a second look", async ({ page }) => {
    const sent = await fakeExplanations(page);
    await page.goto("/teacher/explanations");
    await expect(page.getByText("Who likes tea?")).toBeVisible();
    await expect(page.getByText("Ben says he drinks tea every morning, so B fits.")).toBeVisible();
    await expect(page.getByText("Written by AI (claude-test): 10 words")).toBeVisible();
    await page.getByRole("button", { name: "Satisfied: approve it" }).click();
    await expect(page.getByText("Satisfied: the text is approved.")).toBeVisible();

    await page.getByRole("button", { name: "Change the mark" }).click();
    await page.getByRole("button", { name: "Not satisfied" }).click();
    await page.getByLabel("What is wrong, in your words").fill("Name the words of the text.");
    await page.getByRole("button", { name: "Approve my correction" }).click();
    await expect(page.getByText("Choose why.")).toBeVisible();
    await page.getByRole("radio", { name: "Too long" }).click();
    await page.getByLabel("English").fill("Ben drinks tea every morning.");
    expect(await axeViolations(page)).toEqual([]);
    await page.getByRole("button", { name: "Approve my correction" }).click();
    await expect(
      page.getByText("Not satisfied (Too long): your correction is approved."),
    ).toBeVisible();
    expect(sent).toEqual([
      { satisfied: true },
      {
        satisfied: false,
        reason: "too_long",
        comment: "Name the words of the text.",
        texts: { ...DRAFT.texts, en: "Ben drinks tea every morning." },
      },
    ]);
  });
});
