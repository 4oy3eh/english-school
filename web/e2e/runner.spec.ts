// The test runner (step 3.2b), at each viewport of the config: a student
// answers, flags a question, reloads mid-test and resumes where they were,
// reviews and hands in; a test whose time runs out ends by itself, the
// teacher gives more minutes and the student starts them with the answers
// kept. Each test makes its own student and test, named for its viewport.
import { type Browser, type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { createStudent, logInAs, nameOf } from "./accounts.ts";
import { axeViolations } from "./axe.ts";
import { readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/**
 * Gives the seeded exam's Reading & Writing to one student as the teacher:
 * 30 minutes, open from an hour ago until `closesInMs` from now; its id.
 */
async function giveTest(
  page: Page,
  title: string,
  studentId: number,
  closesInMs: number,
): Promise<number> {
  const now = Date.now();
  const response = await page.request.post("/api/assignments", {
    data: {
      title,
      exam_id: readSeed().examId,
      papers: ["reading_writing"],
      minutes: 30,
      opens_at: new Date(now - HOUR_MS).toISOString(),
      closes_at: new Date(now + closesInMs).toISOString(),
      students: [{ student_id: studentId, extra_minutes: 0 }],
    },
  });
  expect(response.status(), `give ${title}`).toBe(201);
  return ((await response.json()) as { id: number }).id;
}

/** Logs a new student in; their first page. */
async function logInStudent(browser: Browser, username: string): Promise<Page> {
  const page = await logInAs(browser, username, PASSWORD);
  await expect(page.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  return page;
}

/** Starts the test `title` from "My tests"; the runner opens. */
async function startTest(page: Page, title: string): Promise<void> {
  await page.getByRole("link", { name: "My tests" }).click();
  const item = page.getByRole("listitem").filter({ hasText: title });
  await item.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Start the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
}

/** The navigator of a running test. */
function navigator(page: Page) {
  return page.getByRole("navigation", { name: "Parts and questions" });
}

/** Opens a part through the navigator and waits for its heading. */
async function openPart(page: Page, title: string): Promise<void> {
  await navigator(page)
    .getByRole("button", { name: new RegExp(`^${title}`) })
    .click();
  await expect(page.getByRole("heading", { level: 2, name: title, exact: true })).toBeVisible();
}

/** Waits until the server took an answer the page sends. */
function answerSaved(page: Page) {
  return page.waitForResponse(
    (response) =>
      response.request().method() === "PUT" &&
      response.url().includes("/answers/") &&
      response.status() === 200,
  );
}

/** Checks the page as shown: no sideways scroll, axe and Impeccable clean. */
async function expectClean(page: Page, cdpPort: number, what: string): Promise<void> {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, `${what}: pixels of sideways scroll`).toBe(0);
  expect(await axeViolations(page), `${what}: axe violations`).toEqual([]);
  expect(await impeccableFindings(page, cdpPort), `${what}: Impeccable findings`).toEqual([]);
}

test("a student answers, reloads mid-test, reviews and hands in", async ({
  page,
  browser,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("rita", testInfo);
  const title = nameOf("Runner hand in", testInfo);
  await giveTest(page, title, await createStudent(page, username, PASSWORD), 3 * HOUR_MS);
  const student = await logInStudent(browser, username);
  await startTest(student, title);
  await expect(student.getByText("Time left: 30 min")).toBeVisible();

  const saved = answerSaved(student);
  await student.getByRole("radio", { name: /Closed/ }).click();
  await saved;
  await expect(student.getByText("Saved", { exact: true })).toBeVisible();
  await student.getByRole("button", { name: "Review later" }).click();
  await expect(
    navigator(student).getByRole("button", { name: "Question 1, answered, to review" }),
  ).toBeVisible();
  await expectClean(student, cdpPort, "a part");

  const shown = student.waitForResponse((response) => response.url().endsWith("/section"));
  await student.getByRole("button", { name: "Next part" }).click();
  await shown;
  await student.reload();
  await expect(
    student.getByRole("heading", { level: 2, name: "Reading Part 2", exact: true }),
  ).toBeVisible();
  await openPart(student, "Reading Part 1");
  await expect(student.getByRole("radio", { name: /Closed/ })).toBeChecked();
  await expect(
    navigator(student).getByRole("button", { name: "Question 1, answered, to review" }),
  ).toBeVisible();

  await openPart(student, "Writing Part 1");
  const typed = answerSaved(student);
  // No blur: the answer is sent after a pause in typing.
  await student.getByRole("textbox", { name: "Write 25 words." }).fill("See you on Tuesday.");
  await typed;
  await student.reload();
  await expect(student.getByRole("textbox", { name: "Write 25 words." })).toHaveValue(
    "See you on Tuesday.",
  );

  await student.getByRole("banner").getByRole("button", { name: "Review and hand in" }).click();
  await expect(student.getByRole("heading", { name: "Review your answers" })).toBeVisible();
  await expect(student.getByText("1 question is flagged to review.")).toBeVisible();
  await expectClean(student, cdpPort, "the review");
  await student.getByRole("button", { name: "Hand in the test" }).click();
  const dialog = student.getByRole("alertdialog", { name: "Hand in the test?" });
  await dialog.getByRole("button", { name: "Hand in", exact: true }).click();
  await expect(student.getByText("You handed in the test. Your answers are saved.")).toBeVisible();
  await student.getByRole("link", { name: "Back to My tests" }).click();
  const item = student.getByRole("listitem").filter({ hasText: title });
  await expect(item.getByText("You have finished this test.")).toBeVisible();
});

test("the time runs out, the teacher gives more and the student goes on", async ({
  page,
  browser,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("timur", testInfo);
  const title = nameOf("Runner time up", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  // Logged in first: the test closes 20 s after it is made, and the close
  // time cuts its minutes, so its time runs out then.
  const student = await logInStudent(browser, username);
  const testId = await giveTest(page, title, studentId, 20_000);
  await startTest(student, title);
  await expect(student.getByText(/Time left: 0:\d\d/)).toBeVisible();
  await student.getByRole("radio", { name: /Closed/ }).click();
  await expect(student.getByText("The time is up. Your answers are saved.")).toBeVisible({
    timeout: 40_000,
  });

  await page.goto(`/teacher/tests/${testId}`);
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row).toContainText("time is up");
  await row.getByRole("button", { name: "Give time" }).click();
  const dialog = page.getByRole("dialog", { name: `Give ${username} more time` });
  await dialog.getByLabel("Minutes (1–600)").fill("10");
  await dialog.getByRole("button", { name: "Give the minutes" }).click();
  await expect(dialog).toBeHidden();
  await expect(row).toContainText("10 min given, not started yet");

  await student.reload();
  await student.getByRole("button", { name: "Start (10 min)" }).click();
  await expect(student.getByText("Time left: 10 min")).toBeVisible();
  await expect(student.getByRole("radio", { name: /Closed/ })).toBeChecked();
});
