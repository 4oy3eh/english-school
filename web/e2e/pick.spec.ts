// Picking one's name from a test's link (step 5.1i), at each viewport of the
// config: the teacher makes a student without a password and opens the
// test's link; the student picks the name, makes up a password and lands on
// "My tests"; the name then shows as taken and logs in only with that
// password; the teacher frees it. Names are the viewport's own.
import { type Browser, type Page, expect, test } from "@playwright/test";
import { nameOf } from "./accounts.ts";
import { WEB_URL, readSeed, storageStateOf } from "./env.ts";

test.use({ storageState: storageStateOf("teacher") });

/** An hour in milliseconds. */
const HOUR_MS = 3_600_000;

/** A page in a browser context of its own, with nobody logged in. */
async function anonymousPage(browser: Browser): Promise<Page> {
  const context = await browser.newContext({
    baseURL: WEB_URL,
    storageState: { cookies: [], origins: [] },
  });
  return context.newPage();
}

/** A student without a password and an open test of the seeded exam for them. */
async function studentAndTest(page: Page, name: string): Promise<{ id: number; testId: number }> {
  const created = await page.request.post("/api/students", { data: { username: name } });
  expect(created.status()).toBe(201);
  const { id } = (await created.json()) as { id: number };
  const now = Date.now();
  const test = await page.request.post("/api/assignments", {
    data: {
      title: `Test for ${name}`,
      exam_id: readSeed().examId,
      papers: ["listening"],
      minutes: null,
      opens_at: new Date(now - HOUR_MS).toISOString(),
      closes_at: new Date(now + HOUR_MS).toISOString(),
      students: [{ student_id: id, extra_minutes: 0 }],
    },
  });
  expect(test.status()).toBe(201);
  return { id, testId: ((await test.json()) as { id: number }).id };
}

test("a student picks their name, makes up a password and comes back with it", async ({
  page,
  browser,
}, testInfo) => {
  const name = nameOf("Picker", testInfo);
  const { testId } = await studentAndTest(page, name);

  // The teacher's menu shows the link.
  await page.goto("/teacher/tests");
  await page.getByRole("button", { name: `Actions for Test for ${name}` }).click();
  await page.getByRole("menuitem", { name: "Students' link" }).click();
  await expect(page.getByRole("textbox", { name: "Link" })).toHaveValue(
    `${WEB_URL}/pick/${testId}`,
  );
  await page.getByRole("button", { name: "Close" }).click();

  const student = await anonymousPage(browser);
  await student.goto(`/pick/${testId}`);
  await expect(student.getByRole("heading", { level: 1, name: `Test for ${name}` })).toBeVisible();
  await student.getByRole("button", { name, exact: true }).click();
  await student.getByLabel("New password (at least 8 characters)").fill("my-secret-1");
  await student.getByLabel("The same password again").fill("my-secret-2");
  await student.getByRole("button", { name: "This is me: continue" }).click();
  await expect(student.getByText("The two passwords are different.")).toBeVisible();
  await student.getByLabel("The same password again").fill("my-secret-1");
  await student.getByRole("button", { name: "This is me: continue" }).click();
  await expect(student.getByRole("heading", { level: 1, name: "My tests" })).toBeVisible();

  // Someone else on the link: the name is taken and wants the password.
  const other = await anonymousPage(browser);
  await other.goto(`/pick/${testId}`);
  await other.getByRole("button", { name: `${name} In progress` }).click();
  await other.getByLabel("Password").fill("a-wrong-guess");
  await other.getByRole("button", { name: "Continue" }).click();
  await expect(other.getByText(/^Wrong password/)).toBeVisible();
  await other.getByLabel("Password").fill("my-secret-1");
  await other.getByRole("button", { name: "Continue" }).click();
  await expect(other.getByRole("heading", { level: 1, name: "My tests" })).toBeVisible();

  // The teacher frees it: the name is free on the link again.
  await page.goto("/teacher/students");
  await page.getByRole("button", { name: `Actions for ${name}` }).click();
  await page.getByRole("menuitem", { name: "Free the name" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Free the name" }).click();
  await expect(page.getByRole("row", { name: new RegExp(name) })).toContainText("no password yet");
  await student.goto(`/pick/${testId}`);
  await expect(student.getByRole("button", { name, exact: true })).toBeVisible();
});
