// The content folder (step 2.2a): the bank lists the exams of the school's
// content folder and imports one with a button; Settings › Content sets the
// folder and goes back to the default. The bank's list is mocked: the
// tests never read the private content repository, and the server's own
// default folder does not exist next to `e2e/.server`.
import { mkdirSync } from "node:fs";
import path from "node:path";
import { type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { SERVER_DIR, readSeed, storageStateOf } from "./env.ts";
import { EXAM_TITLE } from "./exam.ts";
import { test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });
// The Settings test changes the school's folder, so the tests run in order
// and once: both screens are a teacher's desktop screens (docs/DESIGN.md);
// pages.spec.ts checks them at a phone's width too.
test.describe.configure({ mode: "serial" });
test.skip(({ viewport }) => (viewport?.width ?? 0) < 1024, "Runs once, at desktop width");

/** The folder route, as the browser calls it. */
const FOLDER_ROUTE = "**/api/exams/content-folder";

/** The import route, as the browser calls it. */
const IMPORT_ROUTE = "**/api/exams/content-folder/import";

/** A content folder with an exam in the bank, one not, and a broken one. */
const FOLDER = {
  path: "C:\\school\\english-school-content",
  is_default: false,
  found: true,
  exams: [
    { folder: "a2-key", title: "Key in the bank", level: "A2_KEY", imported: true },
    { folder: "b1-new", title: "Preliminary to import", level: "B1_PRELIMINARY", imported: false },
  ],
  unreadable: [{ folder: "notes", reason: "no .json file in the folder" }],
};

/** Answers the bank's list with `FOLDER`, and `import` with `status` and `body`. */
async function mockFolder(page: Page, status: number, body: object): Promise<void> {
  await page.route(FOLDER_ROUTE, (route) => route.fulfill({ json: FOLDER }));
  await page.route(IMPORT_ROUTE, (route) => route.fulfill({ status, json: body }));
}

/** The bank's "From the content folder" block. */
function folderBlock(page: Page) {
  return page.getByRole("region", { name: "From the content folder" });
}

test("the bank lists the folder's exams and imports one as a draft", async ({ page }) => {
  const { examId } = readSeed();
  await mockFolder(page, 201, { id: examId, sections: 8, items: 12, assets: 4, unused: [] });
  await page.goto("/teacher/exams");
  const block = folderBlock(page);
  await expect(block.getByText("C:\\school\\english-school-content")).toBeVisible();
  await expect(block.getByText("In the bank", { exact: true })).toBeVisible();
  await expect(block.getByText("Cannot be imported: no .json file in the folder")).toBeVisible();
  await expect(block.getByRole("button", { name: /Import Key in the bank/u })).toHaveCount(0);
  expect(await axeViolations(page), "axe violations").toEqual([]);

  const imported = page.waitForRequest(IMPORT_ROUTE);
  await block.getByRole("button", { name: "Import Preliminary to import" }).click();
  expect((await imported).postDataJSON()).toEqual({ folder: "b1-new" });
  await expect(page).toHaveURL(new RegExp(`/teacher/exams/${examId}$`, "u"));
  await expect(page.getByRole("heading", { level: 1, name: EXAM_TITLE })).toBeVisible();
});

test("a refused import shows why, with the server's words", async ({ page }) => {
  await mockFolder(page, 409, { reason: "exam made-up-b1 is imported already" });
  await page.goto("/teacher/exams");
  const block = folderBlock(page);
  await block.getByRole("button", { name: "Import Preliminary to import" }).click();
  await expect(block.getByText("This exam is in the bank already.")).toBeVisible();
  await expect(block.getByText("exam made-up-b1 is imported already")).toBeVisible();
});

test("Settings sets the content folder and goes back to the default", async ({ page }) => {
  const folder = path.join(SERVER_DIR, "content-e2e");
  mkdirSync(path.join(folder, "exams"), { recursive: true });
  await page.goto("/teacher/settings/content");
  await expect(page.getByRole("link", { name: "Content" })).toHaveAttribute("aria-current", "page");
  await expect(page.getByText("It has no exams folder.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Use the default" })).toHaveCount(0);
  expect(await axeViolations(page), "axe violations").toEqual([]);

  const field = page.getByRole("textbox", { name: "Folder" });
  await field.fill(folder);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("It holds 0 exams.")).toBeVisible();
  await expect(field).toHaveValue(folder);

  await page.getByRole("button", { name: "Use the default" }).click();
  await expect(page.getByText("It has no exams folder.")).toBeVisible();
  await expect(field).toHaveValue(/english-school-content$/u);
  await expect(page.getByRole("button", { name: "Use the default" })).toHaveCount(0);
});
