// The teacher's results (step 3.3c), at each viewport of the config: a
// student hands in a test (through the API), the list of tests and the
// results say a task waits for the teacher, the teacher opens the work,
// turns a wrong answer right and marks the writing by its subscales (step
// 4.2a; no AI provider takes the job, so its marking waits), and the results then
// say "marked". The feedback by skill (step 4.2b) waits for every mark, then
// for the AI; no provider takes it here either, so the report leaves it out
// and tells the teacher so (approving it is tested in
// `crates/server/tests/feedback.rs`). The results page and the work pass axe and the detector.
// "Add this answer to the key" (step 3.3c2) runs on a copy of the seeded
// exam, since it publishes the exam again; so does a proposal of Claude's
// for the key (step 5 of `docs/MCP.md`), made through `/mcp` with the
// server's worker token and approved on the results. The report to print (step
// 3.3d): the marks by skill with the Cambridge scale and the writing, the
// bar and the teacher's note off the paper. Each test makes its own
// student and test, named for its viewport.
import { type Page, expect } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import { createStudent, logInAs, nameOf } from "./accounts.ts";
import { axeViolations } from "./axe.ts";
import { SERVER_DIR, SERVER_PORT, readSeed, storageStateOf } from "./env.ts";
import { impeccableFindings, test } from "./impeccable.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Password of the accounts these tests make, new for each run. */
const PASSWORD = randomUUID();

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/** An item of the student's view of an attempt. */
interface ViewItem {
  /** Item id. */
  id: number;
  /** The question. */
  item: { prompt?: string };
}

/** Gives the exam's Reading & Writing to one student, open for an hour more; its id. */
async function giveTest(
  page: Page,
  title: string,
  studentId: number,
  examId = readSeed().examId,
): Promise<number> {
  const now = Date.now();
  const response = await page.request.post("/api/assignments", {
    data: {
      title,
      exam_id: examId,
      papers: ["reading_writing"],
      minutes: 30,
      opens_at: new Date(now - HOUR_MS).toISOString(),
      closes_at: new Date(now + HOUR_MS).toISOString(),
      students: [{ student_id: studentId, extra_minutes: 0 }],
    },
  });
  expect(response.status(), `give ${title}`).toBe(201);
  return ((await response.json()) as { id: number }).id;
}

/** As the student of `page`, joins test `testId`, saves `answers` by prompt and hands in. */
async function handIn(page: Page, testId: number, answers: Record<string, string>) {
  const joined = await page.request.post(`/api/my/assignments/${testId}/join`);
  expect(joined.status(), "join").toBe(201);
  const attempt = ((await joined.json()) as { attempt_id: number }).attempt_id;
  const view = (await (await page.request.get(`/api/my/attempts/${attempt}`)).json()) as {
    sections: { items: ViewItem[] }[];
  };
  const items = view.sections.flatMap((section) => section.items);
  for (const [prompt, answer] of Object.entries(answers)) {
    const item = items.find((each) => each.item.prompt === prompt);
    expect(item, prompt).toBeDefined();
    const saved = await page.request.put(`/api/my/attempts/${attempt}/answers/${item?.id}`, {
      data: { answer, revision: 1 },
    });
    expect(saved.status(), prompt).toBe(200);
  }
  const submitted = await page.request.post(`/api/my/attempts/${attempt}/submit`);
  expect(submitted.status(), "hand in").toBe(200);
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

/** Shows the section `title` of the work, its button named with `flag` when the list flags it, and waits for its heading. */
async function openSection(page: Page, title: string, flag = ""): Promise<void> {
  const nav = page.getByRole("navigation", { name: "Sections" });
  const name = flag === "" ? title : `${title} ${flag}`;
  await nav.getByRole("button", { name, exact: true }).click();
  await expect(page.getByRole("heading", { level: 2, name: title, exact: true })).toBeVisible();
}

test("the teacher marks the writing and turns a wrong answer right", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("rosa", testInfo);
  const title = nameOf("Results", testInfo);
  const testId = await giveTest(page, title, await createStudent(page, username, PASSWORD));
  const student = await logInAs(anonymousPage, username, PASSWORD);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  await handIn(student, testId, {
    "What does the sign say?": "A",
    "Write 25 words.": "Dear Ann, see you on Tuesday at the shop.",
  });

  await page.goto("/teacher/tests");
  const testRow = page.getByRole("row").filter({ hasText: title });
  await testRow.getByRole("link", { name: "Results: 1 to mark" }).first().click();
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  const row = page.getByRole("row").filter({ hasText: username });
  await expect(row).toContainText("1 task waits for your marks");
  await expect(page.getByRole("link", { name: "Download as CSV" })).toBeVisible();
  await expectClean(page, cdpPort, "the results");

  await row.getByRole("link", { name: username }).click();
  await expect(page.getByRole("heading", { level: 1, name: username })).toBeVisible();
  await expect(page.getByText(/^Wrong/)).toBeVisible();
  await expect(
    page.getByText("The AI writes the feedback once every task is marked."),
  ).toBeVisible();
  await page.getByRole("button", { name: "Mark right" }).click();
  await expect(page.getByText("Marked by you; the key gave 0.")).toBeVisible();
  await expectClean(page, cdpPort, "a work");

  await openSection(page, "Writing Part 1", "to mark");
  await expect(page.getByText("Waits for your marks", { exact: true })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Write 25 words." })).toHaveValue(
    "Dear Ann, see you on Tuesday at the shop.",
  );
  // No AI provider takes the job here, so the AI's marking waits and the
  // teacher marks each subscale of A2 Key's scale, 0 to 5 each.
  await expect(page.getByText("Waiting for the AI to mark it.", { exact: false })).toBeVisible();
  for (const [subscale, mark] of [
    ["Content", "4"],
    ["Organisation", "3"],
    ["Language", "4"],
  ] as const) {
    const marks = page.getByRole("group", { name: `Your mark for ${subscale}` });
    await marks.getByRole("button", { name: mark, exact: true }).click();
    await expect(marks.getByRole("button", { name: mark, exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  }
  await expect(page.getByText("(3 of 5)")).toBeVisible();
  await expect(page.getByText("(11 of 15)")).toBeVisible();
  await expect(page.getByText("Waiting for the AI to write the feedback.")).toBeVisible();
  await expectClean(page, cdpPort, "a writing task marked by subscales");

  await page
    .getByRole("navigation", { name: "Breadcrumb" })
    .getByRole("link", { name: "Results", exact: true })
    .click();
  await expect(page.getByRole("row").filter({ hasText: username })).toContainText("marked");
});

/** A published copy of the seeded exam; its id. */
async function publishedCopy(page: Page): Promise<number> {
  const copied = await page.request.post(`/api/exams/${readSeed().examId}/copy`);
  expect(copied.status(), "copy the exam").toBe(201);
  const id = ((await copied.json()) as { id: number }).id;
  const published = await page.request.post(`/api/exams/${id}/publish`);
  expect(published.status(), "publish the copy").toBe(204);
  return id;
}

test("the teacher adds a student's answer to the key", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const examId = await publishedCopy(page);
  const username = nameOf("tomas", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, nameOf("Key", testInfo), studentId, examId);
  const student = await logInAs(anonymousPage, username, PASSWORD);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  await handIn(student, testId, { "There is a lot of ___.": "rivalry" });

  await page.goto(`/teacher/tests/${testId}/results/${studentId}`);
  await expect(page.getByRole("heading", { level: 1, name: username })).toBeVisible();
  await openSection(page, "Reading Part 5");
  await page.getByRole("button", { name: "Add this answer to the key" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Add “rivalry” to the key?" });
  await expect(dialog).toBeVisible();
  await expectClean(page, cdpPort, "the question before adding to the key");
  await dialog.getByRole("button", { name: "Add and publish" }).click();
  await expect(page.getByText("In the key and published.")).toBeVisible();
  await expect(page.getByText("Marked by you; the key gave 0.")).toBeVisible();

  const exam = (await (await page.request.get(`/api/exams/${examId}`)).json()) as {
    sections: { items: { item: { prompt?: string; accepted?: string[] } }[] }[];
  };
  const gap = exam.sections
    .flatMap((section) => section.items)
    .find((each) => each.item.prompt === "There is a lot of ___.");
  expect(gap?.item.accepted).toContain("rivalry");
});

/** The id of the item asking `prompt` in `studentId`'s work at test `testId`. */
async function workItem(page: Page, testId: number, studentId: number, prompt: string) {
  const work = `/api/assignments/${testId}/students/${studentId}/work`;
  const { sections } = (await (await page.request.get(work)).json()) as {
    sections: { items: ViewItem[] }[];
  };
  const item = sections
    .flatMap((section) => section.items)
    .find((each) => each.item.prompt === prompt);
  expect(item, prompt).toBeDefined();
  return item?.id;
}

/** Calls MCP tool `name` with `args` as Claude Code on this PC does; its structured answer. */
async function mcpTool(page: Page, name: string, args: object): Promise<unknown> {
  const token = readFileSync(path.join(SERVER_DIR, ".data", "ai-worker-token"), "utf8").trim();
  const response = await page.request.post(`http://127.0.0.1:${SERVER_PORT}/mcp`, {
    headers: {
      authorization: `Bearer ${token}`,
      accept: "application/json, text/event-stream",
      "mcp-protocol-version": "2025-06-18",
    },
    data: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } },
  });
  expect(response.status(), `MCP ${name}`).toBe(200);
  const { result } = (await response.json()) as {
    result: { isError: boolean; structuredContent: unknown };
  };
  expect(result.isError, `MCP ${name}: ${JSON.stringify(result)}`).toBe(false);
  return result.structuredContent;
}

test("the teacher adds an answer Claude proposed to the key", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const examId = await publishedCopy(page);
  const username = nameOf("rosa", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, nameOf("Proposal", testInfo), studentId, examId);
  const student = await logInAs(anonymousPage, username, PASSWORD);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  await handIn(student, testId, { "There is a lot of ___.": "rivalry" });
  const item = await workItem(page, testId, studentId, "There is a lot of ___.");
  await mcpTool(page, "propose_key_answer", {
    model_id: "claude-opus-5-5",
    test: testId,
    proposals: [{ item, answer: "rivalry", reason: "A noun of competing that fits the gap." }],
  });

  await page.goto(`/teacher/tests/${testId}/results`);
  const proposals = page.getByRole("region", { name: "Answers Claude proposes for the key" });
  await expect(proposals).toBeVisible();
  await expect(proposals.getByText("A noun of competing that fits the gap.")).toBeVisible();
  await expectClean(page, cdpPort, "the key's proposals");
  await proposals.getByRole("button", { name: "Add to the key" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Add “rivalry” to the key?" });
  await expect(dialog).toBeVisible();
  await expectClean(page, cdpPort, "the question before adding a proposal");
  await dialog.getByRole("button", { name: "Add and publish" }).click();
  await expect(page.getByText("“rivalry” is in the key and published.")).toBeVisible();
  await expect(proposals.getByRole("button", { name: "Add to the key" })).toHaveCount(0);
});

/**
 * As the teacher of `page`, gives each subscale of the writing of
 * `studentId`'s work at test `testId` (A2 Key: content, organisation,
 * language, 0 to 5 each) the mark `each`.
 */
async function markWriting(page: Page, testId: number, studentId: number, each: number) {
  const work = `/api/assignments/${testId}/students/${studentId}`;
  const { sections } = (await (await page.request.get(`${work}/work`)).json()) as {
    sections: { items: ViewItem[] }[];
  };
  const writing = sections
    .flatMap((section) => section.items)
    .find((each) => each.item.prompt === "Write 25 words.");
  for (const subscale of ["content", "organisation", "language"]) {
    const marked = await page.request.put(`${work}/marks/${writing?.id}/subscales/${subscale}`, {
      data: { mark: each },
    });
    expect(marked.status(), `mark the writing's ${subscale}`).toBe(200);
  }
}

test("the teacher prints a student's report with the Cambridge scale", async ({
  page,
  anonymousPage,
  cdpPort,
}, testInfo) => {
  test.setTimeout(120_000);
  const username = nameOf("pavel", testInfo);
  const studentId = await createStudent(page, username, PASSWORD);
  const testId = await giveTest(page, nameOf("Report", testInfo), studentId);
  const student = await logInAs(anonymousPage, username, PASSWORD);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
  const text = "Dear Ann, see you on Tuesday at the shop.";
  await handIn(student, testId, {
    "What does the sign say?": "B",
    "Who likes tea?": "B",
    "Write 25 words.": text,
  });

  await page.goto(`/teacher/tests/${testId}/results/${studentId}`);
  const writingRow = page.getByRole("row").filter({ hasText: /^Writing/ });
  await expect(writingRow).toContainText("after the marking");
  await page.getByRole("link", { name: "Print the report" }).click();
  await expect(page.getByRole("heading", { level: 1, name: username })).toBeVisible();
  await expect(
    page.getByText("1 task waits for your marks: mark it before printing."),
  ).toBeVisible();

  // Reading 3 of 5 (a blank "no" row is right) is 18 of 30, 114; writing
  // 12 of 15 is 24 of 30, 135; no Listening in the test, so no overall score.
  await markWriting(page, testId, studentId, 4);
  await page.reload();
  await expect(page.getByRole("row").filter({ hasText: /^Reading/ })).toContainText("114A1");
  await expect(page.getByRole("row").filter({ hasText: /^Writing/ })).toContainText("135A2");
  await expect(page.getByRole("row").filter({ hasText: /^Total/ })).toContainText(
    "none: the test left out a skill",
  );
  await expect(page.getByText(text)).toBeVisible();
  await expect(page.getByText("Mark: 12 of 15")).toBeVisible();
  // Every mark is in: the AI's feedback waits, unapproved, so it is left out.
  await expect(page.getByRole("note")).toHaveText(
    /^The feedback by skill is not approved, so the report leaves it out\./,
  );
  await expect(page.getByRole("heading", { name: "Feedback by skill" })).toHaveCount(0);
  await expectClean(page, cdpPort, "the report");

  // On paper: the report without the bar.
  await page.emulateMedia({ media: "print" });
  await expect(page.getByRole("button", { name: "Print" })).toBeHidden();
  await expect(page.getByRole("link", { name: "Back to the work" })).toBeHidden();
  await expect(page.getByRole("note")).toBeHidden();
  await expect(page.getByRole("heading", { level: 2, name: "Marks by skill" })).toBeVisible();
});
