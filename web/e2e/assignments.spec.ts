// Tests (step 3.1b), at each viewport of the config: a teacher gives the
// seeded exam to two students found by group, both start it from their own
// browsers, and a student not given it sees nothing and is refused. Once a
// student started, the exam stays and the test is not deleted. Each test
// uses names of its own viewport, so the viewports can run side by side.
import { type Browser, type Page, type TestInfo, expect, test } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { WEB_URL, storageStateOf } from "./env.ts";
import { EXAM_TITLE } from "./exam.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** A name no other test or viewport uses. */
function nameOf(base: string, testInfo: TestInfo): string {
  return `${base}-${testInfo.project.name}`;
}

/** Creates a student account as the teacher; its id. */
async function createStudent(page: Page, username: string): Promise<number> {
  const response = await page.request.post("/api/students", {
    data: { username, password: PASSWORD },
  });
  expect(response.status(), `create ${username}`).toBe(201);
  return ((await response.json()) as { id: number }).id;
}

/** Creates a group of `studentIds` as the teacher. */
async function createGroup(page: Page, name: string, studentIds: number[]): Promise<void> {
  const response = await page.request.post("/api/groups", {
    data: { name, level: "A2_KEY", student_ids: studentIds },
  });
  expect(response.status(), `create ${name}`).toBe(201);
}

/** Logs in through the login page in a new browser context, without the teacher's session. */
async function logInAs(browser: Browser, username: string): Promise<Page> {
  const context = await browser.newContext({
    baseURL: WEB_URL,
    storageState: { cookies: [], origins: [] },
  });
  const page = await context.newPage();
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  return page;
}

/** Picks `option` in the select labelled `label`. */
async function pick(page: Page, label: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

/** Fills in a test of the seeded exam for the group's students and saves it. */
async function giveTest(page: Page, title: string, group: string): Promise<void> {
  await page.goto("/teacher/tests");
  await page.getByRole("link", { name: "New test" }).click();
  await page.getByLabel("Title").fill(title);
  await pick(page, "Exam", EXAM_TITLE);
  await page.getByRole("checkbox", { name: /^Reading & Writing/ }).click();
  await pick(page, "Level", "A2 Key");
  await pick(page, "Group", `${group} · A2 Key`);
  await page.getByRole("button", { name: "Choose all shown" }).click();
  await expect(page.getByRole("heading", { name: "2 students chosen" })).toBeVisible();
  await page.getByRole("button", { name: "Save the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tests" })).toBeVisible();
}

/** Starts the test `title` from "My tests" as a student. */
async function startTest(page: Page, title: string): Promise<void> {
  await page.getByRole("link", { name: "My tests" }).click();
  const item = page.getByRole("listitem").filter({ hasText: title });
  await item.getByRole("button", { name: "Start" }).click();
  const dialog = page.getByRole("alertdialog", { name: `Start ${title}?` });
  await expect(dialog).toContainText("35 min");
  await dialog.getByRole("button", { name: "Start the test" }).click();
  await expect(item.getByText("You have started this test.")).toBeVisible();
}

test("two students of a group start a test and another student is refused", async ({
  page,
  browser,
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
    await startTest(await logInAs(browser, username), title);
  }
  const outsider = await logInAs(browser, clara);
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
  browser,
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
  await startTest(await logInAs(browser, dana), title);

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
