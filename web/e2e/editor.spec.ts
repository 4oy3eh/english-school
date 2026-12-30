// The exam editor: a published exam is edited into a new draft version and
// published; a question without a key holds publishing back until it is
// fixed, and the editor with it on show passes axe and Impeccable; a change
// the server refuses keeps the teacher in the editor until it is saved; a
// picture is uploaded under a free name; every item type has
// its form, and new ones are filled until they publish. Each test edits its
// own copy of the seeded exam (`POST /api/exams/{id}/copy`), so the seeded
// one and the lesson on it stay as they are.
import { type Locator, type Page, expect } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** A copy of the seeded exam, a draft of version 1; returns its id. */
async function copyExam(page: Page): Promise<number> {
  const response = await page.request.post(`/api/exams/${readSeed().examId}/copy`);
  expect(response.status()).toBe(201);
  const created: { id: number } = await response.json();
  return created.id;
}

/** Opens the editor of exam `id`. */
async function openEditor(page: Page, id: number): Promise<void> {
  await page.goto(`/teacher/exams/${id}/edit`);
  await expect(page.getByRole("link", { name: "Edit", exact: true })).toHaveAttribute(
    "aria-current",
    "page",
  );
}

/** Picks section `title` in the editor's section list. */
async function pickSection(page: Page, title: string): Promise<void> {
  await page
    .getByRole("navigation", { name: "Sections" })
    .getByRole("button", { name: title })
    .click();
  await expect(page.getByRole("heading", { level: 2, name: title }).first()).toBeVisible();
}

/** Adds a question of `type` at the end of the open section. */
async function addQuestion(page: Page, type: string): Promise<void> {
  await page.getByRole("combobox", { name: "Type of the new question" }).click();
  await page.getByRole("option", { name: type, exact: true }).click();
  await page.getByRole("button", { name: "Add a question" }).click();
}

test("a published exam is edited into version 2 and published", async ({ page, viewport }) => {
  test.skip((viewport?.width ?? 0) < 1024, "Runs once, at desktop width");
  const id = await copyExam(page);
  expect((await page.request.post(`/api/exams/${id}/publish`)).status()).toBe(204);
  await openEditor(page, id);
  await page.getByRole("button", { name: "Edit as a new draft" }).click();
  await expect(page.getByText("Draft of version 2.")).toBeVisible();

  await pickSection(page, "Listening Part 1");
  const answer = page.getByRole("textbox", { name: "Correct answer 1" });
  await answer.fill("Wednesday");
  await expect(page.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await page.reload();
  await pickSection(page, "Listening Part 1");
  await expect(answer).toHaveValue("Wednesday");

  await page.getByRole("button", { name: "Publish" }).click();
  await expect(page.getByText("Version 2 is published and lessons use it.")).toBeVisible();
  const exam = await (await page.request.get(`/api/exams/${id}`)).json();
  expect([exam.version, exam.sections[2].items[0].item.accepted]).toEqual([2, ["Wednesday"]]);
});

/**
 * Opens a copy of the seeded exam in the editor and adds a question without
 * a key to its first section; the new question's region.
 */
async function openWithKeylessQuestion(page: Page): Promise<Locator> {
  await openEditor(page, await copyExam(page));
  await expect(page.getByRole("button", { name: "Publish" })).toBeEnabled();
  await page.getByRole("button", { name: "Add a question" }).click();
  const added = page.getByRole("region", { name: "Question 2" });
  await expect(added.getByText("To fix before publishing:")).toBeVisible();
  return added;
}

test("a question without a key holds publishing back", async ({ page }) => {
  const added = await openWithKeylessQuestion(page);
  const publish = page.getByRole("button", { name: "Publish" });
  await expect(page.getByText("1 problem to fix before publishing.")).toBeVisible();
  await expect(publish).toBeDisabled();
  const sections = page.getByRole("navigation", { name: "Sections" });
  await expect(sections.getByRole("button", { name: /Reading Part 1.*to fix/u })).toBeVisible();

  await added.getByRole("combobox", { name: "Correct option" }).click();
  await page.getByRole("option", { name: "A", exact: true }).click();
  await expect(added.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await expect(added.getByText("To fix before publishing:")).toBeHidden();
  await expect(publish).toBeEnabled();
});

// Apart from the test above: the scan is most of the work, and together the
// two took 28 s of the 30 s a test has in the gate.
test("the editor with a problem on show fits the width, passes axe and Impeccable", async ({
  page,
  cdpPort,
}) => {
  await openWithKeylessQuestion(page);
  await expect(page.getByText("1 problem to fix before publishing.")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, "pixels of sideways scroll").toBe(0);
  expect(await axeViolations(page), "axe violations (rule: elements)").toEqual([]);
  expect(await impeccableFindings(page, cdpPort), "Impeccable findings").toEqual([]);
});

test("a change the server refuses keeps the teacher in the editor", async ({ page, viewport }) => {
  test.skip((viewport?.width ?? 0) < 1024, "Runs once, at desktop width");
  const id = await copyExam(page);
  await openEditor(page, id);
  const refuse = `**/api/exams/${id}/draft`;
  await page.route(refuse, (route) =>
    route.request().method() === "PUT" ? route.fulfill({ status: 500 }) : route.fallback(),
  );
  await page.getByRole("textbox", { name: "Title", exact: true }).fill("Renamed in the editor");
  await expect(page.getByText("Not saved: the server did not take the change.")).toBeVisible();

  const leave = page.getByRole("alertdialog", { name: "Leave the editor?" });
  await page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("link").click();
  await expect(leave).toBeVisible();
  await leave.getByRole("button", { name: "Stay in the editor" }).click();
  await expect(page).toHaveURL(new RegExp(`/teacher/exams/${id}/edit$`, "u"));

  await page.unroute(refuse);
  await page.getByRole("button", { name: "Retry" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("link").click();
  await expect(page.getByRole("heading", { level: 1, name: "Exams" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Renamed in the editor" })).toBeVisible();
});

test("a picture is uploaded under a free name", async ({ page, viewport }) => {
  test.skip((viewport?.width ?? 0) < 1024, "Runs once, at desktop width");
  const id = await copyExam(page);
  await openEditor(page, id);
  const question = page.getByRole("region", { name: "Question 1" });
  const chooser = page.waitForEvent("filechooser");
  await question.getByRole("button", { name: "Upload a picture…" }).click();
  await (
    await chooser
  ).setFiles({ name: "sign.png", mimeType: "image/png", buffer: Buffer.from("a new sign") });
  // The copy has a sign.png already: the new one gets a number.
  await expect(question.getByRole("combobox", { name: "Picture with the question" })).toHaveText(
    /sign-2\.png/u,
  );
  await expect(question.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
});

test("every type of question has its form", async ({ page, viewport, cdpPort }) => {
  test.skip((viewport?.width ?? 0) < 1024, "Runs once, at desktop width");
  // Two axe scans and the detector: 12 s alone, past 30 s under the gate's load.
  test.setTimeout(60_000);
  const id = await copyExam(page);
  await openEditor(page, id);

  await pickSection(page, "Reading Part 5");
  const transformation = page.getByRole("region", { name: "Question 1" });
  await expect(transformation.getByRole("textbox", { name: "Key word" })).toHaveValue("IDEA");
  await expect(
    transformation.getByRole("textbox", { name: "Answer 1, first half 1" }),
  ).not.toHaveValue("");
  expect(await axeViolations(page), "axe violations (rule: elements)").toEqual([]);

  await pickSection(page, "Writing Part 1");
  await expect(page.getByRole("combobox", { name: "Who marks it" })).toBeVisible();
  await pickSection(page, "Listening Part 5");
  await expect(page.getByRole("textbox", { name: "Colour 1" })).not.toHaveValue("");

  await pickSection(page, "Reasoning");
  const row = page.getByRole("region", { name: "Question 1" });
  await expect(row.getByRole("checkbox", { name: "This row should be marked" })).toBeVisible();
  await expect(row.getByRole("spinbutton", { name: "Marks" })).toHaveCount(0);
  const drawing = page.getByRole("region", { name: "Question 3" });
  await expect(drawing.getByText("Answer key", { exact: true })).toBeVisible();
  expect(await axeViolations(page), "axe violations (rule: elements)").toEqual([]);
  expect(await impeccableFindings(page, cdpPort), "Impeccable findings").toEqual([]);

  // A drawing is not offered: its key is changed by export and import.
  await page.getByRole("combobox", { name: "Type of the new question" }).click();
  await expect(page.getByRole("option")).toHaveText([
    "Choose one option",
    "Fill the gap",
    "Key word transformation",
    "Writing",
    "Colour the picture",
    "Mark the row",
  ]);
});

test("new questions of the other types are filled until they publish", async ({
  page,
  viewport,
}) => {
  test.skip((viewport?.width ?? 0) < 1024, "Runs once, at desktop width");
  const id = await copyExam(page);
  await openEditor(page, id);
  const publish = page.getByRole("button", { name: "Publish" });

  await pickSection(page, "Reading Part 5");
  await addQuestion(page, "Key word transformation");
  const added = page.getByRole("region", { name: "Question 3" });
  await expect(added.getByText("To fix before publishing:")).toBeVisible();
  await expect(publish).toBeDisabled();
  await added.getByRole("textbox", { name: "Key word" }).fill("IDEA");
  await added.getByRole("textbox", { name: "Second sentence with the gap" }).fill("It ____ plan.");
  await added.getByRole("textbox", { name: "Answer 1, first half 1" }).fill("is a");
  await added.getByRole("textbox", { name: "Answer 1, second half 1" }).fill("good idea");
  await expect(added.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await expect(added.getByText("To fix before publishing:")).toBeHidden();

  await pickSection(page, "Writing Part 1");
  await addQuestion(page, "Writing");
  const writing = page.getByRole("region", { name: "Question 2" });
  await expect(writing.getByText("To fix before publishing:")).toBeVisible();
  await writing.getByRole("spinbutton", { name: "Fewest words" }).fill("100");
  await expect(writing.getByRole("status").filter({ hasText: "Saved" })).toBeVisible();
  await expect(writing.getByText("To fix before publishing:")).toBeHidden();
  await expect(publish).toBeEnabled();
});
