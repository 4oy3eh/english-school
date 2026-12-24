// Screenshots each `.card` of a notice-cards HTML file into a transparent
// PNG named by its `data-name`, at twice the CSS size.
// Usage: node shoot_cards.mjs <the app's web/ folder> <cards.html> <out dir>
// Playwright comes from the app's `web/` folder (its end-to-end tests).
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [webDir, htmlPath, outDir] = process.argv.slice(2);
if (!webDir || !htmlPath || !outDir) {
  throw new Error("usage: node shoot_cards.mjs <web dir> <cards.html> <out dir>");
}
const require = createRequire(path.join(webDir, "package.json"));
const { chromium } = require("@playwright/test");

/** Room around a card for its shadow and its rotated corners, in CSS pixels. */
const MARGIN_X = 14;
const MARGIN_Y = 18;

const browser = await chromium.launch();
// Tall enough for every card one under another: a clip outside the viewport
// comes out cut.
const page = await browser.newPage({ deviceScaleFactor: 2, viewport: { width: 1400, height: 4000 } });
await page.goto(pathToFileURL(htmlPath).href);
const cards = await page.locator(".card").all();
for (const card of cards) {
  const name = await card.getAttribute("data-name");
  const box = await card.boundingBox();
  if (!name || !box) {
    throw new Error("a card without data-name or not shown");
  }
  const file = path.join(outDir, `${name}.png`);
  await page.screenshot({
    path: file,
    omitBackground: true,
    clip: {
      x: box.x - MARGIN_X,
      y: box.y - MARGIN_Y,
      width: box.width + 2 * MARGIN_X,
      height: box.height + 2 * MARGIN_Y,
    },
  });
  console.log(file);
}
await browser.close();
