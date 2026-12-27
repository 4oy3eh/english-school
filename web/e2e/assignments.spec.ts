// Tests (step 3.1b), at each viewport of the config: a teacher gives the
// seeded exam to two students found by group, both start it from their own
// browsers, and a student not given it sees nothing and is refused. Once a
// student started, the exam stays and the test is not deleted. An on-site
// test (step 5.1d) waits for the teacher's "Start now", and then its start
// and minutes stay. Each test uses names of its own viewport, so the
// viewports can run side by side.
import { type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import {
  type AnonymousPage,
  createStudent as createAccount,
  logInAs as logIn,
  nameOf,
  test,
} from "./accounts.ts";
import { storageStateOf } from "./env.ts";
import { EXAM_TITLE } from "./exam.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** Creates a student account with {@link PASSWORD} as the teacher; its id. */
function createStudent(page: Page, username: string): Promise<number> {
  return createAccount(page, username, PASSWORD);
}

/** Creates a group of `studentIds` as the teacher. */
async function createGroup(page: Page, name: string, studentIds: number[]): Promise<void> {
  const response = await page.request.post("/api/groups", {
    data: { name, level: "A2_KEY", student_ids: studentIds },
  });
  expect(response.status(), `create ${name}`).toBe(201);
}

/** Logs in with {@link PASSWORD} in a browser of its own; the student's first page. */
async function logInAs(anonymousPage: AnonymousPage, username: string): Promise<Page> {
  const page = await logIn(anonymousPage, username, PASSWORD);
  await expect(page.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  return page;
}

/** Picks `option` in the select labelled `label`. */
async function pick(page: Page, label: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

/**
 * Fills in a test of the seeded exam for the group's students and saves
 * it: in a window, or on site waiting for "Start now".
 */
async function giveTest(page: Page, title: string, group: string, onSite = false): Promise<void> {
  await page.goto("/teacher/tests");
  await page.getByRole("link", { name: "New test" }).click();
  await page.getByLabel("Title").fill(title);
  await pick(page, "Exam", EXAM_TITLE);
  await page.getByRole("checkbox", { name: /^Reading & Writing/ }).click();
  if (onSite) {
    await page.getByRole("radio", { name: /^On site/ }).click();
    await expect(page.getByLabel("Starts", { exact: true })).toHaveValue("");
  }
  await pick(page, "Level", "A2 Key");
  await pick(page, "Group", `${group} · A2 Key`);
  await page.getByRole("button", { name: "Choose all shown" }).click();
  await expect(page.getByRole("heading", { name: "2 students chosen" })).toBeVisible();
  await page.getByRole("button", { name: "Save the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tests" })).toBeVisible();
}

/** Starts the test `title` from "My tests" as a student: the test opens. */
async function startTest(page: Page, title: string): Promise<void> {
  await page.getByRole("link", { name: "My tests" }).click();
  const item = page.getByRole("listitem").filter({ hasText: title });
  await item.getByRole("button", { name: "Start" }).click();
  const dialog = page.getByRole("alertdialog", { name: `Start ${title}?` });
  await expect(dialog).toContainText("35 min");
  await dialog.getByRole("button", { name: "Start the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
}

test("two students of a group start a test and another student is refused", async ({
  page,
  anonymousPage,
}, testInfo) => {
  // Three accounts made and three logins: each checks a password with
  // Argon2, which takes seconds on the debug server under the full gate.
  test.setTimeout(90_000);
  const anna = nameOf("anna", testInfo);
  const boris = nameOf("boris", testInfo);
  const clara = nameOf("clara", testInfo);
  const group = nameOf("Tuesday A2", testInfo);
  const title = nameOf("A2 Key listening", testInfo);
  const ids = [await createStudent(page, anna), await createStudent(page, boris)];
  await createStudent(page, clara);
  await createGroup(page, group, ids);
  await giveTest(page, title, group);

  for (const username of [anna, boris]) {
    await startTest(await logInAs(anonymousPage, username), title);
  }
  const outsider = await logInAs(anonymousPage, clara);
  await outsider.getByRole("link", { name: "My tests" }).click();
  await expect(outsider.getByText("No tests for you now.")).toBeVisible();
  const tests = (await (await page.request.get("/api/assignments")).json()) as {
    id: number;
    title: string;
  }[];
  const testId = tests.find((each) => each.title === title)?.id;
  const refused = await outsider.request.post(`/api/my/assignments/${testId}/join`);
  expect(refused.status()).toBe(404);

  await page.reload();
  const row = page.getByRole("row").filter({ hasText: title });
  await expect(row).toContainText("Started: 2 of 2");
});

test("a test a student started keeps its exam and is not deleted", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(60_000);
  const dana = nameOf("dana", testInfo);
  const egor = nameOf("egor", testInfo);
  const group = nameOf("Thursday A2", testInfo);
  const title = nameOf("A2 Key kept", testInfo);
  await createGroup(page, group, [
    await createStudent(page, dana),
    await createStudent(page, egor),
  ]);
  await giveTest(page, title, group);
  await startTest(await logInAs(anonymousPage, dana), title);

  await page.reload();
  await page.getByRole("link", { name: title }).click();
  await expect(
    page.getByText("A student has started, so the exam and its papers stay."),
  ).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Exam" })).toBeDisabled();
  await expect(page.getByRole("button", { name: `Take ${dana} out of the test` })).toBeDisabled();

  await page.getByRole("link", { name: "Back to tests" }).click();
  await page.getByRole("button", { name: `Actions for ${title}` }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  const dialog = page.getByRole("alertdialog", { name: `Delete the test ${title}?` });
  await dialog.getByRole("button", { name: "Delete the test" }).click();
  await expect(dialog).toContainText("A student has started this test, so it stays.");
  await dialog.getByRole("button", { name: "Keep the test" }).click();
  await expect(page.getByRole("link", { name: title })).toBeVisible();
});

test("an on-site test waits for Start now and then keeps its start", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(90_000);
  const fedor = nameOf("fedor", testInfo);
  const galina = nameOf("galina", testInfo);
  const group = nameOf("Friday A2", testInfo);
  const title = nameOf("A2 Key on site", testInfo);
  await createGroup(page, group, [
    await createStudent(page, fedor),
    await createStudent(page, galina),
  ]);
  await giveTest(page, title, group, true);
  const row = page.getByRole("row").filter({ hasText: title });
  await expect(row).toContainText("On site, when you start it");

  const student = await logInAs(anonymousPage, fedor);
  await student.getByRole("link", { name: "My tests" }).click();
  const item = student.getByRole("listitem").filter({ hasText: title });
  await expect(item).toContainText("Everyone starts together when the teacher starts the test.");
  await expect(item).toContainText("It has not started yet.");
  await expect(item.getByRole("button", { name: "Start" })).toHaveCount(0);

  await page.getByRole("button", { name: `Actions for ${title}` }).click();
  await page.getByRole("menuitem", { name: "Start now" }).click();
  const confirm = page.getByRole("alertdialog", { name: `Start ${title} now?` });
  await confirm.getByRole("button", { name: "Start now" }).click();
  await expect(confirm).toBeHidden();
  await expect(row).toContainText("On site, from");

  // My tests reads the list every few seconds while a test waits for its start.
  await item.getByRole("button", { name: "Start" }).click();
  const dialog = student.getByRole("alertdialog", { name: `Start ${title}?` });
  await expect(dialog).toContainText("The test started for everyone. Your time ends at");
  await dialog.getByRole("button", { name: "Start the test" }).click();
  await expect(student.getByRole("heading", { level: 1, name: title })).toBeVisible();

  await page.reload();
  await page.getByRole("link", { name: title }).click();
  await expect(
    page.getByText("A student has joined, so the start and the minutes stay."),
  ).toBeVisible();
  await expect(page.getByLabel("Starts", { exact: true })).toBeDisabled();
  await expect(page.getByLabel("Minutes for the whole test")).toBeDisabled();
  await expect(page.getByRole("radio", { name: /^In a window/ })).toBeDisabled();
  await page.getByRole("button", { name: "Save the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tests" })).toBeVisible();

  // The test's lesson opens from the list, with the student who joined.
  await page.getByRole("button", { name: `Actions for ${title}` }).click();
  await page.getByRole("menuitem", { name: "Open the lesson" }).click();
  await expect(page.getByText("Mock exam: each student answers alone")).toBeVisible();
  await expect(page.getByRole("row").filter({ hasText: fedor })).toContainText("answering");
});
