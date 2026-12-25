// The teacher's exam preview shows every item type as students see it,
// with the answer key: each section of the made-up exam renders, fits the
// width and passes axe and Impeccable; the new fields work (a word count,
// a pool letter that fits once, the key word's limits, marking a row); a
// picture is coloured and drawn on in its window.
import { type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** The sections of the made-up exam. */
const SECTIONS = [
  "Reading Part 1",
  "Reading Part 2",
  "Listening Part 1",
  "Writing Part 1",
  "Reading Part 5",
  "Listening Part 4",
  "Listening Part 5",
  "Reasoning",
];

/** Opens the preview of the seeded exam. */
async function openPreview(page: Page): Promise<void> {
  await page.goto(`/teacher/exams/${readSeed().examId}`);
  await expect(page.getByRole("navigation", { name: "Sections" })).toBeVisible();
}

/** Shows the section `title` and waits for its heading. */
async function openSection(page: Page, title: string): Promise<void> {
  const nav = page.getByRole("navigation", { name: "Sections" });
  await nav.getByRole("button", { name: title, exact: true }).click();
  await expect(page.getByRole("heading", { level: 2, name: title, exact: true })).toBeVisible();
}

test("every section renders, fits the width, passes axe and Impeccable", async ({
  page,
  cdpPort,
}) => {
  // Eight sections, each scanned by axe and the detector: about 4 s each.
  test.setTimeout(120_000);
  await openPreview(page);
  for (const title of SECTIONS) {
    await openSection(page, title);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, `${title}: pixels of sideways scroll`).toBe(0);
    expect(await axeViolations(page), `${title}: axe violations`).toEqual([]);
    expect(await impeccableFindings(page, cdpPort), `${title}: Impeccable findings`).toEqual([]);
  }
});

test("a writing task counts the words typed", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Writing Part 1");
  await expect(page.getByText("Choose one of the tasks in this part.")).toBeVisible();
  await page.getByRole("textbox", { name: "Write 25 words." }).fill("Dear Ann, see you soon.");
  await expect(page.getByText("5 words", { exact: true })).toBeVisible();
  await expect(page.getByText("Marking guide: Mentions the day.")).toBeVisible();
});

test("a pool letter is struck through once per question that chose it", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Listening Part 4");
  const pool = page.getByRole("region", { name: "Choose from" });
  await page.getByRole("combobox", { name: "Ann talks about" }).click();
  await page.getByRole("option", { name: "A", exact: true }).click();
  await expect(pool.getByText("(chosen once)")).toBeAttached();
  // "Rule icy": a taken letter can be chosen again, and is struck through again.
  await page.getByRole("combobox", { name: "Ben talks about" }).click();
  await page.getByRole("option", { name: "A (chosen once)" }).click();
  await expect(pool.getByText("(chosen 2 times)")).toBeAttached();
});

test("a key word transformation shows its limits and its halves", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reading Part 5");
  await expect(page.getByText("Use of English", { exact: true })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Missing words" })).toBeVisible();
  await expect(
    page.getByText("Use between 2 and 5 words, including the word given."),
  ).toBeVisible();
  await expect(page.getByText("it is / it's | a good idea")).toBeVisible();
  await expect(page.getByText("Use no more than 1 word.")).toBeVisible();
  await expect(page.getByText("Partly right, 1 mark:")).toBeVisible();
});

test("a row is marked and unmarked", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reasoning");
  const row = page.getByRole("checkbox", { name: "3874 — 3847" });
  await row.click();
  await expect(row).toBeChecked();
  await row.click();
  await expect(row).not.toBeChecked();
  await expect(page.getByText("mark it", { exact: true })).toBeVisible();
});

/** Draws a stroke across the middle of the picture in the open window. */
async function drawStroke(page: Page): Promise<void> {
  const box = await page.getByRole("dialog").locator("img").boundingBox();
  if (!box) {
    throw new Error("the picture of the drawing window has no box");
  }
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x - 40, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 20, { steps: 5 });
  await page.mouse.move(x + 40, y, { steps: 5 });
  await page.mouse.up();
}

test("a picture is coloured, and closing with changes asks first", async ({ page, cdpPort }) => {
  test.setTimeout(60_000);
  await openPreview(page);
  await openSection(page, "Listening Part 5");
  await page.getByRole("button", { name: "Colour the picture" }).click();
  const window = page.getByRole("dialog", { name: "Colour the ball." });
  await expect(window.getByRole("button", { name: "blue" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await window.getByRole("button", { name: "red" }).click();
  await expect(window.getByRole("button", { name: "red" })).toHaveAttribute("aria-pressed", "true");
  expect(await axeViolations(page), "drawing window: axe violations").toEqual([]);
  expect(await impeccableFindings(page, cdpPort), "drawing window: Impeccable").toEqual([]);
  await drawStroke(page);
  await window.getByRole("button", { name: "Done" }).click();
  await expect(window).toBeHidden();
  const picture = page.getByRole("button", { name: "Change your colouring" });
  await expect(picture.locator("[data-strokes] path")).toHaveCount(1);

  await picture.click();
  await window.getByRole("button", { name: "Undo" }).click();
  await window.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Keep drawing" }).click();
  await expect(window).toBeVisible();
  await window.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Close without them" }).click();
  await expect(window).toBeHidden();
  await expect(picture.locator("[data-strokes] path")).toHaveCount(1);
  await expect(page.getByText("Answer: The ball is red.")).toBeVisible();
});

test("a drawing is drawn with a pen, and the key shows on the picture", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Reasoning");
  await expect(page.getByRole("img", { name: "The answer drawn on the picture" })).toBeVisible();
  await expect(page.getByText("Answer: ink in the marked areas")).toBeVisible();
  await page.getByRole("button", { name: "Draw on the picture" }).click();
  const window = page.getByRole("dialog", { name: "Draw what is missing." });
  await expect(window.getByRole("button", { name: "Eraser" })).toHaveCount(0);
  await drawStroke(page);
  await window.getByRole("button", { name: "Done" }).click();
  await expect(window).toBeHidden();
  await expect(
    page.getByRole("button", { name: "Change your drawing" }).locator("[data-strokes] path"),
  ).toHaveCount(1);
});
