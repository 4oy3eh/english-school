// Picking one's name from a test's link (step 5.1i), at each viewport of the
// config: the teacher makes a student without a password, names the test's
// link (`/winter-2026/b1-1630-green-apple`, owner 2026-12-25) and copies it;
// the student picks the name, makes up a password and lands on "My tests";
// the name then shows as taken and logs in only with that password; the
// teacher frees it and draws a new link, and the old one stops working.
// Names are the viewport's own.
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

/** A test's link as the server makes it: a season, then the name and two words. */
const LINK = /^\/(?:winter|spring|summer|autumn)-\d{4}\/[a-z0-9]+(?:-[a-z0-9]+)*$/;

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

/** The link in the test's "Students' link" dialog, which stays open. */
async function openLinkDialog(page: Page, title: string): Promise<string> {
  await page.goto("/teacher/tests");
  await page.getByRole("button", { name: `Actions for ${title}` }).click();
  await page.getByRole("menuitem", { name: "Students' link" }).click();
  const link = await page.getByRole("textbox", { name: "Link" }).inputValue();
  expect(link.startsWith(WEB_URL)).toBe(true);
  return link.slice(WEB_URL.length);
}

test("a student picks their name, makes up a password and comes back with it", async ({
  page,
  browser,
}, testInfo) => {
  const name = nameOf("Picker", testInfo);
  const title = `Test for ${name}`;
  const { testId } = await studentAndTest(page, name);

  // The teacher names the link in the test's form, then copies it.
  await page.goto(`/teacher/tests/${testId}`);
  await page.getByLabel("Name in the students' link").fill("B1-1630");
  await page.getByRole("button", { name: "Save the test" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Tests" })).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"], { origin: WEB_URL });
  const link = await openLinkDialog(page, title);
  expect(link).toMatch(LINK);
  expect(link).toContain("/b1-1630-");
  await page.getByRole("button", { name: "Copy the link" }).click();
  await expect(page.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`${WEB_URL}${link}`);
  await page.getByRole("button", { name: "Close" }).click();

  const student = await anonymousPage(browser);
  await student.goto(link);
  await expect(student.getByRole("heading", { level: 1, name: title })).toBeVisible();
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
  await other.goto(link);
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
  await student.goto(link);
  await expect(student.getByRole("button", { name, exact: true })).toBeVisible();
});

test("a new link replaces the old one, and a path that is no link is not found", async ({
  page,
  browser,
}, testInfo) => {
  const name = nameOf("Relinked", testInfo);
  await studentAndTest(page, name);
  const old = await openLinkDialog(page, `Test for ${name}`);
  await page.getByRole("button", { name: "New link" }).click();
  const field = page.getByRole("textbox", { name: "Link" });
  await expect(field).not.toHaveValue(`${WEB_URL}${old}`);
  const renewed = (await field.inputValue()).slice(WEB_URL.length);
  expect(renewed).toMatch(LINK);
  expect(renewed.split("/")[2]?.split("-")[0]).toBe("a2");

  const student = await anonymousPage(browser);
  await student.goto(old);
  await expect(student.getByText(/^This test is not open now/)).toBeVisible();
  await student.goto(renewed);
  await expect(student.getByRole("button", { name, exact: true })).toBeVisible();
  await student.goto("/not-a-season/a2-green-apple");
  await expect(student.getByRole("heading", { level: 1, name: "Page not found" })).toBeVisible();
});
