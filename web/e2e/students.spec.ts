// The "Students" section (step 3.1a), at each viewport of the config: a
// teacher creates a student account and the student logs in with it, sets a
// new password, makes, edits and deletes a group, and lets in a student
// whose logins wait after wrong passwords. Each test uses names of its own
// viewport, so the viewports can run side by side.
import { type Browser, type Page, type TestInfo, expect, request, test } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { WEB_URL, storageStateOf } from "./env.ts";

test.use({ storageState: storageStateOf("teacher") });

/** Passwords of the accounts these tests make, new for each run. */
const FIRST = randomUUID();
const SECOND = randomUUID();
const WRONG = randomUUID();

/** A name no other test or viewport uses. */
function nameOf(base: string, testInfo: TestInfo): string {
  return `${base}-${testInfo.project.name}`;
}

/**
 * The row of the table `table` ("Accounts" or "Groups") whose first cell
 * starts with `name`: a student's cell also holds the wait after wrong
 * passwords.
 */
function rowOf(page: Page, table: "Accounts" | "Groups", name: string) {
  const escaped = name.replaceAll(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return page
    .getByRole("region", { name: table })
    .getByRole("row")
    .filter({ has: page.getByRole("cell", { name: new RegExp(`^${escaped}( |$)`) }) });
}

/**
 * Logs in through the login page in a new browser context; the page after
 * it. The context starts without the teacher's session, which `test.use`
 * would otherwise give it too.
 */
async function logInAs(browser: Browser, username: string, password: string): Promise<Page> {
  const context = await browser.newContext({
    baseURL: WEB_URL,
    storageState: { cookies: [], origins: [] },
  });
  const page = await context.newPage();
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  await page.getByRole("button", { name: "Log in" }).click();
  return page;
}

/** Creates a student account through the dialog of the page. */
async function createStudent(page: Page, username: string, password: string): Promise<void> {
  await page.getByRole("button", { name: "New student" }).click();
  const dialog = page.getByRole("dialog", { name: "New student" });
  await dialog.getByLabel("Username").fill(username);
  await dialog.getByLabel("Password").fill(password);
  await dialog.getByRole("button", { name: "Create the account" }).click();
  await expect(dialog).toBeHidden();
  await expect(rowOf(page, "Accounts", username)).toBeVisible();
}

test("a teacher creates a student who logs in, then gives a new password", async ({
  page,
  browser,
}, testInfo) => {
  const username = nameOf("vera", testInfo);
  await page.goto("/teacher/students");
  await createStudent(page, username, FIRST);

  const student = await logInAs(browser, username, FIRST);
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();

  await rowOf(page, "Accounts", username)
    .getByRole("button", { name: `Actions for ${username}` })
    .click();
  await page.getByRole("menuitem", { name: "New password" }).click();
  const dialog = page.getByRole("dialog", { name: `A new password for ${username}` });
  await dialog.getByLabel("Password").fill(SECOND);
  await dialog.getByRole("button", { name: "Set the new password" }).click();
  await expect(dialog).toBeHidden();

  // The old session has ended.
  await student.reload();
  await expect(student.getByRole("heading", { level: 1, name: "Log in" })).toBeVisible();
  const again = await logInAs(browser, username, SECOND);
  await expect(again.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
});

test("a taken username is refused inside the dialog", async ({ page }) => {
  await page.goto("/teacher/students");
  await page.getByRole("button", { name: "New student" }).click();
  const dialog = page.getByRole("dialog", { name: "New student" });
  await dialog.getByLabel("Username").fill("STUDENT");
  await dialog.getByLabel("Password").fill(SECOND);
  await dialog.getByRole("button", { name: "Create the account" }).click();
  await expect(dialog.getByText("Another account has this username.")).toBeVisible();
});

test("a group is made, edited and deleted", async ({ page }, testInfo) => {
  const name = nameOf("Tuesday", testInfo);
  const renamed = nameOf("Thursday", testInfo);
  await page.goto("/teacher/students");
  await page.getByRole("button", { name: "New group" }).click();
  let dialog = page.getByRole("dialog", { name: "New group" });
  await dialog.getByLabel("Name").fill(name);
  await dialog.getByRole("combobox", { name: "Level" }).click();
  await page.getByRole("option", { name: "B1 Preliminary" }).click();
  await dialog.getByRole("checkbox", { name: "student", exact: true }).check();
  await dialog.getByRole("button", { name: "Save the group" }).click();
  await expect(dialog).toBeHidden();
  await expect(rowOf(page, "Groups", name)).toContainText("B1 Preliminary");
  await expect(rowOf(page, "Accounts", "student")).toContainText(name);

  await rowOf(page, "Groups", name)
    .getByRole("button", { name: `Actions for ${name}` })
    .click();
  await page.getByRole("menuitem", { name: "Edit" }).click();
  dialog = page.getByRole("dialog", { name: "Edit the group" });
  await dialog.getByLabel("Name").fill(renamed);
  await dialog.getByRole("button", { name: "Save the group" }).click();
  await expect(rowOf(page, "Groups", renamed)).toBeVisible();

  await rowOf(page, "Groups", renamed)
    .getByRole("button", { name: `Actions for ${renamed}` })
    .click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  const ask = page.getByRole("alertdialog", { name: `Delete the group ${renamed}?` });
  await ask.getByRole("button", { name: "Keep the group" }).click();
  await expect(rowOf(page, "Groups", renamed)).toBeVisible();
  await rowOf(page, "Groups", renamed)
    .getByRole("button", { name: `Actions for ${renamed}` })
    .click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await ask.getByRole("button", { name: "Delete the group" }).click();
  await expect(rowOf(page, "Groups", renamed)).toHaveCount(0);
});

test("wrong passwords make a login wait until the teacher lets the student in", async ({
  page,
  browser,
}, testInfo) => {
  // Twelve password checks: Argon2 in the debug server takes 2–4 s each
  // while the whole gate runs, more than the default 30 s in all.
  test.setTimeout(90_000);
  const username = nameOf("gleb", testInfo);
  const created = await page.request.post("/api/students", {
    data: { username, password: FIRST },
  });
  expect(created.status()).toBe(201);
  const anonymous = await request.newContext({ baseURL: WEB_URL });
  for (let attempt = 0; attempt < 10; attempt += 1) {
    const response = await anonymous.post("/api/login", {
      data: { username, password: WRONG },
    });
    expect(response.status()).toBe(401);
  }
  await anonymous.dispose();

  const student = await logInAs(browser, username, FIRST);
  await expect(student.getByText("Too many wrong passwords.")).toBeVisible();

  await page.goto("/teacher/students");
  const row = rowOf(page, "Accounts", username);
  await expect(row).toContainText("Waits after wrong passwords");
  await row.getByRole("button", { name: "Let in now" }).click();
  await expect(row).not.toContainText("Waits after wrong passwords");
  await student.getByRole("button", { name: "Log in" }).click();
  await expect(student.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
});
