// The teacher's side of a mock exam lesson (step 5.1e), at each viewport:
// the lesson form opens a mock exam of the seeded exam's Reading & Writing
// for one student; the student (through the API: their screen is step
// 5.1f) cannot join before "Start now", joins after it and answers; the
// teacher's row shows the time running and the answer, the pace switch
// changes who leads the parts, and "Stop the exam" hands the test in.
import { type Page, expect, test } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { createStudent, logInAs, nameOf } from "./accounts.ts";
import { readSeed, storageStateOf } from "./env.ts";

test.use({ storageState: storageStateOf("teacher") });

/** A section of the student's attempt, as far as this test reads it. */
interface AttemptSection {
  id: number;
  items: { id: number }[];
}

/** The id of the only test of the student of `page`. */
async function onlyTest(page: Page): Promise<number> {
  const tests = (await (await page.request.get("/api/my/assignments")).json()) as { id: number }[];
  expect(tests).toHaveLength(1);
  return tests[0]?.id ?? 0;
}

/** Joins test `testId` as the student of `page` and answers its first question. */
async function joinAndAnswer(page: Page, testId: number): Promise<void> {
  const joined = await page.request.post(`/api/my/assignments/${testId}/join`);
  expect(joined.status()).toBe(201);
  const attemptId = ((await joined.json()) as { attempt_id: number }).attempt_id;
  const attempt = (await (await page.request.get(`/api/my/attempts/${attemptId}`)).json()) as {
    sections: AttemptSection[];
  };
  const item = attempt.sections[0]?.items[0]?.id;
  const saved = await page.request.put(`/api/my/attempts/${attemptId}/answers/${item}`, {
    data: { answer: "A", revision: 1 },
  });
  expect(saved.status()).toBe(200);
}

test("a mock exam lesson starts, shows the student's progress and stops", async ({
  page,
  browser,
}, testInfo) => {
  test.setTimeout(60_000);
  const password = randomUUID();
  const username = nameOf("mila", testInfo);
  await createStudent(page, username, password);
  const student = await logInAs(browser, username, password);

  await page.goto(`/teacher/exams/${readSeed().examId}`);
  await page.getByRole("checkbox", { name: username, exact: true }).click();
  await page.getByRole("radio", { name: /^Mock exam/ }).click();
  await page.getByRole("checkbox", { name: /^Listening/ }).click();
  await page.getByRole("button", { name: "Start the lesson" }).click();
  await expect(page.getByText("Mock exam: each student answers alone")).toBeVisible();
  await expect(page.getByText("The test waits for you")).toBeVisible();
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row).toContainText("not started");

  const testId = await onlyTest(student);
  const early = await student.request.post(`/api/my/assignments/${testId}/join`);
  expect(early.status()).toBe(409);

  await page.getByRole("button", { name: "Start now" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Start now" }).click();
  await expect(page.getByText(/^The test started at/)).toBeVisible();
  await joinAndAnswer(student, testId);
  await expect(row).toContainText("answering");
  await expect(row.getByText(/^1 of \d+$/)).toBeVisible();

  await page.getByRole("switch", { name: "You lead the parts" }).click();
  await expect(page.getByText("Students answer only in the part you show.")).toBeVisible();

  await page.getByRole("button", { name: "Stop the exam" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Stop the exam" }).click();
  await expect(page.getByText("Handed in: 1.")).toBeVisible();
  await expect(row).toContainText("handed in");
});
