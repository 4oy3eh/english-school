// The setup project: accounts and the exam through the server's own
// commands, the rest through the API as the teacher, a login through the
// page per role. The database is the throwaway one of `dev-db`.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type APIRequestContext, type Page, expect, test as setup } from "@playwright/test";
import {
  type Role,
  SEED_FILE,
  SERVER_BINARY,
  SERVER_DIR,
  type Seed,
  WEB_URL,
  storageStateOf,
} from "./env.ts";
import { EXAM_TITLE, writeExam } from "./exam.ts";
import { MOVERS_TITLE, writeMoversExam } from "./movers.ts";

/**
 * Password of both accounts, new for each run: only this setup logs in
 * with it, and the tests reuse the saved sessions.
 */
const PASSWORD = randomUUID();

/**
 * Runs a command of the server binary against the test database; its log
 * shows only when it fails (in the thrown error).
 */
function server(args: string[], input = ""): void {
  execFileSync(SERVER_BINARY, args, { cwd: SERVER_DIR, input, stdio: "pipe" });
}

/** The `h1` of each role's first section, where logging in leads. */
const HOME_HEADING: Record<Role, string> = { teacher: "Exams", student: "Flashcards" };

/** Logs `role` in through the login page and saves the session. */
async function signInAs(page: Page, role: Role): Promise<void> {
  await page.goto("/login");
  await page.getByLabel("Username").fill(role);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("heading", { level: 1, name: HOME_HEADING[role] })).toBeVisible();
  await page.context().storageState({ path: storageStateOf(role) });
}

/** Sends a JSON request as the logged-in user; returns the JSON answer, if any. */
async function call(api: APIRequestContext, method: string, url: string, data?: object) {
  const response = await api.fetch(url, { method, data });
  expect(response.ok(), `${method} ${url}: ${response.status()}`).toBe(true);
  return response.status() === 204 ? undefined : ((await response.json()) as unknown);
}

/** The id of the one entry named `name` in a list answer. */
function idOf(list: unknown, key: string, name: string): number {
  const found = (list as Record<string, unknown>[]).find((entry) => entry[key] === name);
  expect(found, `${name} in the list`).toBeDefined();
  return Number(found?.["id"]);
}

/** An hour, in milliseconds. */
const HOUR_MS = 60 * 60 * 1000;

/**
 * As the teacher: publishes the exam, gives the student a deck, opens a
 * lesson, and gives the student a test of the exam open for a day.
 */
async function seedAsTeacher(api: APIRequestContext): Promise<Seed> {
  const exams = await call(api, "GET", "/api/exams");
  const examId = idOf(exams, "title", EXAM_TITLE);
  await call(api, "POST", `/api/exams/${examId}/publish`);
  const moversId = idOf(exams, "title", MOVERS_TITLE);
  await call(api, "POST", `/api/exams/${moversId}/publish`);
  const studentId = idOf(await call(api, "GET", "/api/students"), "username", "student");
  const deck = (await call(api, "POST", "/api/decks", {
    title: "Animals",
    student_ids: [studentId],
  })) as { id: number };
  await call(api, "POST", `/api/decks/${deck.id}/cards`, {
    cards: [
      { front: "cat", back: "кіт" },
      { front: "dog", back: "пес" },
    ],
  });
  const lesson = (await call(api, "POST", "/api/lessons", {
    exam_id: examId,
    student_ids: [studentId],
    control: "teacher",
    answer_mode: "shared",
  })) as { id: number };
  const now = Date.now();
  const assignment = (await call(api, "POST", "/api/assignments", {
    title: "Made-up test for the student",
    exam_id: examId,
    papers: ["listening"],
    minutes: null,
    opens_at: new Date(now - HOUR_MS).toISOString(),
    closes_at: new Date(now + 24 * HOUR_MS).toISOString(),
    students: [{ student_id: studentId, extra_minutes: 0 }],
  })) as { id: number };
  return { examId, moversId, lessonId: lesson.id, testId: assignment.id };
}

setup("seed the accounts, the exams, a deck and a lesson", async ({ page, browser }) => {
  mkdirSync(path.dirname(SEED_FILE), { recursive: true });
  server(["create-user", "teacher", "teacher"], `${PASSWORD}\n`);
  server(["create-user", "student", "student"], `${PASSWORD}\n`);
  server(["import-exam", writeExam(path.join(SERVER_DIR, "source"))]);
  server(["import-exam", writeExam(path.join(SERVER_DIR, "source"), true)]);
  server(["import-exam", writeMoversExam(path.join(SERVER_DIR, "source"))]);

  await signInAs(page, "teacher");
  const seed = await seedAsTeacher(page.request);
  writeFileSync(SEED_FILE, JSON.stringify(seed));

  const student = await browser.newContext({ baseURL: WEB_URL });
  await signInAs(await student.newPage(), "student");
  await student.close();
});
