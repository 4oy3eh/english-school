// The exam bank: the teacher searches, filters and sorts the exams, and the
// filters live in the address; sets the minutes of a draft's papers in its
// preview; cannot unpublish an exam a lesson runs on; copies an exam as a
// draft into the editor; deletes a draft after a question; exports an exam and imports the deleted draft back. The
// seeded A2 exam is published and in an open lesson; the B1 one is a draft
// from 2021.
import path from "node:path";
import { type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { SERVER_DIR, storageStateOf } from "./env.ts";
import { DRAFT_TITLE, EXAM_TITLE, writeExam } from "./exam.ts";
import { test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });
// The last test deletes the draft the others read, so the tests run in
// order and once: the bank is a teacher's desktop screen (docs/DESIGN.md);
// pages.spec.ts checks it at a phone's width too.
test.describe.configure({ mode: "serial" });
test.skip(({ viewport }) => (viewport?.width ?? 0) < 1024, "Runs once, at desktop width");

/**
 * The titles of the seeded exams the table shows, in order: the editor's
 * tests add copies of their own while these run.
 */
async function shownTitles(page: Page): Promise<string[]> {
  const titles = await page.getByRole("table").getByRole("link").allTextContents();
  return titles.filter((title) => title === EXAM_TITLE || title === DRAFT_TITLE);
}

/** The table row of the exam titled exactly `title` (not its copies). */
function rowOf(page: Page, title: string) {
  return page
    .getByRole("row")
    .filter({ has: page.getByRole("link", { name: title, exact: true }) });
}

/** Picks `option` in the bank's select labelled `label`. */
async function pick(page: Page, label: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

test("the search, the filters and the sort narrow and order the bank", async ({ page }) => {
  await page.goto("/teacher/exams");
  await expect.poll(() => shownTitles(page)).toEqual([EXAM_TITLE, DRAFT_TITLE]);

  await pick(page, "Sort by", "Year, newest first");
  await expect.poll(() => shownTitles(page)).toEqual([DRAFT_TITLE, EXAM_TITLE]);
  await pick(page, "Year", "No year");
  await expect.poll(() => shownTitles(page)).toEqual([EXAM_TITLE]);
  await pick(page, "Year", "All years");
  await pick(page, "Status", "Draft");
  await expect.poll(() => shownTitles(page)).toEqual([DRAFT_TITLE]);
  await expect(page).toHaveURL(/status=draft/u);

  // The filters stay when the teacher comes back from a preview.
  await page.getByRole("link", { name: DRAFT_TITLE, exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: DRAFT_TITLE })).toBeVisible();
  await page.goBack();
  await expect.poll(() => shownTitles(page)).toEqual([DRAFT_TITLE]);

  await page.getByLabel("Search by title").fill("nothing like it");
  await expect(page.getByText("No exam matches the filters.")).toBeVisible();
  await page.getByRole("button", { name: "Clear the filters" }).click();
  await expect.poll(() => shownTitles(page)).toEqual([EXAM_TITLE, DRAFT_TITLE]);
});

test("the minutes of each paper are set in the preview", async ({ page }) => {
  await page.goto("/teacher/exams");
  await page.getByRole("link", { name: DRAFT_TITLE, exact: true }).click();
  const sections = page.getByRole("navigation", { name: "Parts and questions" });
  for (const paper of ["Reading", "Writing", "Listening"]) {
    await expect(sections.getByText(paper, { exact: true }).first()).toBeVisible();
  }
  // B1's official minutes.
  await expect(page.getByText("Whole test: 126 min.")).toBeVisible();

  await page.getByLabel("Writing, minutes").fill("0");
  await expect(page.getByText("Each paper takes 1 to 600 minutes.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Save the minutes" })).toBeDisabled();
  await page.getByLabel("Writing, minutes").fill("50");
  await page.getByRole("button", { name: "Save the minutes" }).click();
  await expect(page.getByText("Saved")).toBeVisible();
  await expect(page.getByText("Whole test: 131 min.")).toBeVisible();

  await page.goto("/teacher/exams");
  await expect(rowOf(page, DRAFT_TITLE)).toContainText("Writing 50 min");
});

test("an exam a lesson runs on stays published", async ({ page }) => {
  await page.goto("/teacher/exams");
  await page.getByRole("button", { name: `Actions for ${EXAM_TITLE}`, exact: true }).click();
  await page.getByRole("menuitem", { name: "Unpublish" }).click();
  const dialog = page.getByRole("alertdialog", { name: `Unpublish ${EXAM_TITLE}?` });
  await dialog.getByRole("button", { name: "Unpublish" }).click();
  await expect(dialog.getByText("A lesson on this exam is open.")).toBeVisible();
  expect(await axeViolations(page), "axe violations").toEqual([]);
  await dialog.getByRole("button", { name: "Keep it published" }).click();
  await expect(rowOf(page, EXAM_TITLE)).toContainText("Published");
});

test("an exam is copied as a draft and the copy opens in the editor", async ({ page }) => {
  await page.goto("/teacher/exams");
  const actions = page.getByRole("button", { name: `Actions for ${EXAM_TITLE}`, exact: true });
  const copy = `**/api/exams/*/copy`;
  await page.route(copy, (route) => route.fulfill({ status: 500 }));
  await actions.click();
  await page.getByRole("menuitem", { name: /Copy as a draft/u }).click();
  const failed = page.getByRole("dialog", { name: "The copy was not made" });
  await expect(failed).toBeVisible();
  await failed.getByRole("button", { name: "Close" }).click();
  await expect(failed).toBeHidden();

  await page.unroute(copy);
  await actions.click();
  await page.getByRole("menuitem", { name: /Copy as a draft/u }).click();
  await expect(page).toHaveURL(/\/teacher\/exams\/\d+\/edit$/u);
  await expect(page.getByRole("textbox", { name: "Title", exact: true })).toHaveValue(
    `${EXAM_TITLE} (copy)`,
  );
  await expect(page.getByRole("button", { name: "Publish" })).toBeVisible();
});

test("a draft is deleted after a question", async ({ page }) => {
  await page.goto("/teacher/exams");
  const actions = page.getByRole("button", { name: `Actions for ${DRAFT_TITLE}`, exact: true });
  await actions.click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  const dialog = page.getByRole("alertdialog", { name: `Delete ${DRAFT_TITLE}?` });
  await dialog.getByRole("button", { name: "Keep the exam" }).click();
  await expect.poll(() => shownTitles(page)).toContain(DRAFT_TITLE);

  await actions.click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await dialog.getByRole("button", { name: "Delete the exam" }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(() => shownTitles(page)).toEqual([EXAM_TITLE]);
});

test("an exam is exported, and a draft imported with its folder", async ({ page }) => {
  await page.goto("/teacher/exams");
  await page.getByRole("button", { name: `Actions for ${EXAM_TITLE}`, exact: true }).click();
  const exported = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: /Export/u }).click();
  expect((await exported).suggestedFilename()).toBe("made-up-a2.zip");

  const dir = path.join(SERVER_DIR, "upload");
  const file = writeExam(dir, true);
  await page.getByRole("button", { name: "Import an exam" }).click();
  const dialog = page.getByRole("dialog", { name: "Import an exam" });
  await dialog.locator("input[type=file]").nth(0).setInputFiles(file);
  await dialog.locator("input[type=file]").nth(2).setInputFiles(path.join(dir, "assets"));
  await expect(dialog.getByText("4 files chosen")).toBeVisible();
  // The button fades in from its disabled look; axe measures it once still.
  const importExam = dialog.getByRole("button", { name: "Import the exam" });
  await expect(importExam).toHaveCSS("opacity", "1");
  expect(await axeViolations(page), "axe violations").toEqual([]);
  await importExam.click();
  await expect(page.getByRole("heading", { level: 1, name: DRAFT_TITLE })).toBeVisible();

  // The same exam again is refused, with the server's words for the file.
  await page.goto("/teacher/exams");
  await page.getByRole("button", { name: "Import an exam" }).click();
  await dialog.locator("input[type=file]").nth(0).setInputFiles(file);
  await dialog.locator("input[type=file]").nth(2).setInputFiles(path.join(dir, "assets"));
  await dialog.getByRole("button", { name: "Import the exam" }).click();
  await expect(dialog.getByText("This exam is in the bank already.")).toBeVisible();
  await expect(dialog.getByText("exam made-up-b1 is imported already")).toBeVisible();
});
