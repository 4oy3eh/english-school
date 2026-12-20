// The teacher's exam preview shows every item type as students see it,
// with the answer key: each section of the made-up exam renders, fits the
// width and passes axe and Impeccable; the new fields work (a word count,
// a pool letter that fits once, the key word's limits, marking a row).
import { type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/**
 * The sections of the made-up exam, and how many of their items still show
 * the "cannot be shown yet" placeholder (colouring and drawing, until
 * their canvas arrives).
 */
const SECTIONS: [title: string, placeholders: number][] = [
  ["Reading Part 1", 0],
  ["Reading Part 2", 0],
  ["Listening Part 1", 0],
  ["Writing Part 1", 0],
  ["Reading Part 5", 0],
  ["Listening Part 4", 0],
  ["Listening Part 5", 1],
  ["Reasoning", 1],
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
  for (const [title, placeholders] of SECTIONS) {
    await openSection(page, title);
    await expect(page.getByText(/cannot be shown yet/u), title).toHaveCount(placeholders);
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

test("a pool letter that fits once cannot be chosen twice", async ({ page }) => {
  await openPreview(page);
  await openSection(page, "Listening Part 4");
  await page.getByRole("combobox", { name: "Ann talks about" }).click();
  await page.getByRole("option", { name: "A", exact: true }).click();
  await page.getByRole("combobox", { name: "Ben talks about" }).click();
  await expect(page.getByRole("option", { name: "A used" })).toBeDisabled();
  await expect(page.getByRole("option", { name: "B", exact: true })).toBeEnabled();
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
