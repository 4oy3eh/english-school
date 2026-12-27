// The teacher's side of a mock exam lesson (step 5.1e), at each viewport:
// the lesson form opens a mock exam of the seeded exam's Reading & Writing
// for one student; the student (through the API: their screen is step
// 5.1f) cannot join before "Start now", joins after it and answers; the
// teacher's row shows the time running and the answer, the pace switch
// changes who leads the parts, and "Stop the exam" hands the test in.
// The whole lesson (step 5.1f), in two browsers: the student waits, gets
// the test at "Start now", follows the part the teacher shows, and sees
// which recording plays from the teacher's speaker. Checking together
// (step 5.1g): "Stop the exam" ends the student's test at once; the
// teacher shows a part's answers and how many got each right, without
// names until the teacher turns them on, and no "Give time"; the student
// sees their own answer and the right one.
import { type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { createStudent, logInAs, nameOf, test } from "./accounts.ts";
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
  anonymousPage,
}, testInfo) => {
  test.setTimeout(60_000);
  const password = randomUUID();
  const username = nameOf("mila", testInfo);
  await createStudent(page, username, password);
  const student = await logInAs(anonymousPage, username, password);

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

/** A WAV file of `seconds` of silence: a recording the browser plays. */
function silentWav(seconds: number): Buffer {
  const rate = 8000;
  const samples = rate * seconds;
  const wav = Buffer.alloc(44 + samples);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(36 + samples, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20); // PCM
  wav.writeUInt16LE(1, 22); // mono
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate, 28); // bytes per second
  wav.writeUInt16LE(1, 32); // bytes per sample
  wav.writeUInt16LE(8, 34); // bits per sample
  wav.write("data", 36);
  wav.writeUInt32LE(samples, 40);
  wav.fill(128, 44); // silence in 8-bit PCM
  return wav;
}

test("a student sits a teacher-led mock exam in the lesson", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(60_000);
  const password = randomUUID();
  const username = nameOf("nina", testInfo);
  await createStudent(page, username, password);
  const student = await logInAs(anonymousPage, username, password);
  await page.route("**/assets/talk.mp3", (route) =>
    route.fulfill({ status: 200, contentType: "audio/wav", body: silentWav(20) }),
  );

  await page.goto(`/teacher/exams/${readSeed().examId}`);
  await page.getByRole("checkbox", { name: username, exact: true }).click();
  await page.getByRole("radio", { name: /^Mock exam/ }).click();
  await page.getByRole("checkbox", { name: /^You lead the parts/ }).click();
  await page.getByRole("button", { name: "Start the lesson" }).click();
  await expect(page.getByText("The test waits for you")).toBeVisible();

  await student.goto(new URL(page.url()).pathname);
  await expect(student.getByText("The test has not started yet.")).toBeVisible();
  await page.getByRole("button", { name: "Start now" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Start now" }).click();
  await expect(
    student.getByRole("heading", { level: 2, name: "Reading Part 1", exact: true }),
  ).toBeVisible();

  await student.getByRole("radio", { name: /^A Open/ }).click();
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row.getByText(/^1 of \d+$/)).toBeVisible();

  const shown = page.getByRole("navigation", { name: "Part shown" });
  await shown.getByRole("button", { name: "Reading Part 2" }).click();
  await expect(
    student.getByRole("heading", { level: 2, name: "Reading Part 2", exact: true }),
  ).toBeVisible();
  await student.getByRole("button", { name: "Previous part" }).click();
  await expect(
    student.getByText("Your teacher is showing another part: answer there."),
  ).toBeVisible();
  await expect(student.getByRole("radio", { name: /^A Open/ })).toBeDisabled();

  await shown.getByRole("button", { name: "Listening Part 1" }).click();
  await expect(
    student.getByRole("heading", { level: 2, name: "Listening Part 1", exact: true }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Play the recording" }).click();
  await expect(
    student.getByText("The recording of Listening Part 1 is playing from your teacher's speaker."),
  ).toBeVisible();
  // On site the student's screen has no player of its own.
  await expect(student.getByText("The recording plays from your teacher's speaker.")).toBeVisible();
  await expect(student.locator("audio")).toHaveCount(0);
});

test("the class checks a mock exam together after it ends", async ({
  page,
  anonymousPage,
}, testInfo) => {
  test.setTimeout(60_000);
  const password = randomUUID();
  const username = nameOf("olga", testInfo);
  await createStudent(page, username, password);
  const student = await logInAs(anonymousPage, username, password);

  await page.goto(`/teacher/exams/${readSeed().examId}`);
  await page.getByRole("checkbox", { name: username, exact: true }).click();
  await page.getByRole("radio", { name: /^Mock exam/ }).click();
  await page.getByRole("checkbox", { name: /^Listening/ }).click();
  await page.getByRole("button", { name: "Start the lesson" }).click();
  await page.getByRole("button", { name: "Start now" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Start now" }).click();
  await student.goto(new URL(page.url()).pathname);
  await student.getByRole("radio", { name: /^B Closed/ }).click();
  await expect(student.getByText("Saved", { exact: true })).toBeVisible();

  await page.getByRole("button", { name: "Stop the exam" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Stop the exam" }).click();
  await expect(student.getByText("You handed in the test.")).toBeVisible();
  await expect(page.getByText("Everyone has finished.", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Show this part's answers" }).click();
  await expect(page.getByText("Right: 1 of 1")).toBeVisible();
  await expect(page.getByText("B × 1")).toBeVisible();
  await expect(page.getByText(`${username}: B`)).toHaveCount(0);
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row.getByRole("button", { name: /Give time/ })).toHaveCount(0);
  await page.getByRole("switch", { name: "Show the students' names" }).click();
  await expect(page.getByText(`${username}: B`)).toBeVisible();

  await expect(student.getByRole("heading", { level: 1, name: "Checking together" })).toBeVisible();
  await expect(student.getByRole("radio", { name: /^B Closed/ })).toBeChecked();
  await expect(student.getByText("correct", { exact: true })).toBeVisible();
});
