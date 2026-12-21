// The classroom network switch in a teacher's shell. Opening the real
// server to the network would bind the PC's addresses (a firewall prompt on
// Windows, and every test sharing one server), so the open state comes
// from a fake `/api/network`; the server's side has its own tests
// (`crates/server/tests/network.rs`).
import { type Locator, type Page, expect, test } from "@playwright/test";
import { axeViolations } from "./axe.ts";
import { storageStateOf } from "./env.ts";

/** What the fake answers while the app is open. */
const OPENED = {
  open: true,
  fixed: false,
  addresses: [
    { interface: "Wi-Fi", ip: "192.168.1.20", url: "http://192.168.1.20:8080/login" },
    { interface: "VPN", ip: "10.8.0.2", url: "http://10.8.0.2:8080/login" },
  ],
};

/** What the fake answers while the app is closed. */
const CLOSED = { open: false, fixed: false, addresses: [] };

/** A QR code stand-in: any SVG. */
const QR_SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1"/></svg>';

/**
 * Answers `/api/network` like the server, keeping the switch in memory;
 * `refuse` answers every switch with `409` (no address could be opened).
 */
async function fakeNetwork(page: Page, refuse = false): Promise<void> {
  let state: typeof OPENED | typeof CLOSED = CLOSED;
  await page.route("**/api/network", async (route) => {
    if (route.request().method() === "PUT") {
      if (refuse) {
        await route.fulfill({ status: 409 });
        return;
      }
      const { open } = route.request().postDataJSON() as { open: boolean };
      state = open ? OPENED : CLOSED;
    }
    await route.fulfill({ json: state });
  });
  await page.route("**/api/network/qr?*", (route) =>
    route.fulfill({ contentType: "image/svg+xml", body: QR_SVG }),
  );
}

/** Opens the classroom network dialog from the shell. */
async function openDialog(page: Page, state: "open" | "closed"): Promise<Locator> {
  await page.goto("/teacher/exams");
  await page.getByRole("button", { name: `Network: ${state}` }).click();
  const dialog = page.getByRole("dialog", { name: "Classroom network" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test.describe("teacher", () => {
  test.use({ storageState: storageStateOf("teacher") });

  test("the real server starts closed to the network", async ({ page }) => {
    const dialog = await openDialog(page, "closed");
    const toggle = dialog.getByRole("switch", { name: "Students can connect from this network" });
    await expect(toggle).not.toBeChecked();
    await expect(dialog.getByRole("img")).toHaveCount(0);
  });

  test("opens the app to the network and closes it", async ({ page }) => {
    await fakeNetwork(page);
    const dialog = await openDialog(page, "closed");
    const toggle = dialog.getByRole("switch", { name: "Students can connect from this network" });
    await toggle.click();
    await expect(toggle).toBeChecked();
    for (const { url } of OPENED.addresses) {
      await expect(dialog.getByText(url, { exact: true })).toBeVisible();
      await expect(dialog.getByRole("img", { name: `QR code of ${url}` })).toBeVisible();
    }
    await expect(dialog.getByText("the others belong to a VPN")).toBeVisible();
    await expect(dialog.getByText("If students cannot open the address")).toBeVisible();
    expect(await axeViolations(page), "axe violations").toEqual([]);

    await toggle.click();
    await expect(toggle).not.toBeChecked();
    await expect(dialog.getByRole("img")).toHaveCount(0);
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(page.getByRole("button", { name: "Network: closed" })).toBeVisible();
  });

  test("says what to do when no address could be opened", async ({ page }) => {
    await fakeNetwork(page, true);
    const dialog = await openDialog(page, "closed");
    await dialog.getByRole("switch", { name: "Students can connect from this network" }).click();
    await expect(dialog.getByRole("alert")).toContainText(
      "Connect this computer to the classroom Wi-Fi or network",
    );
  });
});

test.describe("student", () => {
  test.use({ storageState: storageStateOf("student") });

  test("has no network switch", async ({ page }) => {
    await page.goto("/cards");
    await expect(page.getByRole("heading", { level: 1, name: "Flashcards" })).toBeVisible();
    await expect(page.getByRole("button", { name: /^Network:/u })).toHaveCount(0);
  });
});
