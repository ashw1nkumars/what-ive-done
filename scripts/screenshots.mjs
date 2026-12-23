// Regenerates docs/img/*.png from the synthetic session. Needs playwright-core
// and a Chromium (set CHROME to its executable), and a running `wid serve`:
//
//   wid init && scripts/synth_session.py --wid $(which wid) --project .
//   wid serve --port 7899 &
//   CHROME=/path/to/chromium node scripts/screenshots.mjs
//
// OUT overrides the output folder, URL the address of `wid serve`.
import { chromium } from "playwright-core";

const url = process.env.URL ?? "http://127.0.0.1:7899/";
const out = process.env.OUT ?? "docs/img";
const browser = await chromium.launch({ executablePath: process.env.CHROME });

async function open(viewport) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: 1 });
  await page.goto(url);
  await page.waitForSelector(".row");
  await page.waitForTimeout(500);
  return page;
}
/** Step with J until the selected row matches; the list is windowed, so rows are not all in the DOM. */
async function stepTo(page, selector, skip = 0) {
  await page.keyboard.press("k");
  let seen = 0;
  for (let i = 0; i < 400; i++) {
    await page.keyboard.press("j");
    if (await page.locator(`.row.cursor${selector}`).count()) {
      if (seen++ >= skip) return;
    }
  }
  throw new Error(`no row ${selector}`);
}
const shot = async (page, name) => {
  await page.waitForTimeout(450);
  await page.screenshot({ path: `${out}/${name}.png` });
};

// Desktop
{
  const page = await open({ width: 1440, height: 900 });
  await stepTo(page, ":has(.name:text-is('Edit'))", 3);
  await shot(page, "replay-diff");
  await stepTo(page, ".failed");
  await page.click("[role=tab]:text-is('Result')");
  await shot(page, "replay-failures");
  await page.click("[role=tablist][aria-label=View] >> text=Insights");
  await shot(page, "insights");
  await page.close();
}

// Mobile
{
  const page = await open({ width: 390, height: 844 });
  await stepTo(page, ":has(.name:text-is('Edit'))", 3);
  await shot(page, "mobile-replay");
  await page.click(".row.cursor");
  await shot(page, "mobile-detail");
  await page.click("button[aria-label='Close detail']");
  await page.click("[role=tablist][aria-label=View] >> text=Insights");
  await shot(page, "mobile-insights");
  await page.close();
}
await browser.close();
