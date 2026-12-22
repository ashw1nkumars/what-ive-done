// Regenerates docs/img/*.png from the synthetic session. Needs playwright-core
// and a Chromium (set CHROME to its executable), and a running `wid serve`:
//
//   wid init && scripts/synth_session.py --wid $(which wid) --project .
//   wid serve --port 7899 &
//   CHROME=/path/to/chromium node scripts/screenshots.mjs
import { chromium } from "playwright-core";

const url = process.env.URL ?? "http://127.0.0.1:7899/";
const browser = await chromium.launch({ executablePath: process.env.CHROME });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
await page.goto(url);
await page.waitForSelector(".step");

await page.click(".step:has-text('Edit') >> nth=0");
await page.waitForTimeout(300);
await page.screenshot({ path: "docs/img/replay-diff.png" });

await page.click("button.chip:has-text('PostToolUseFailure')");
await page.click(".step >> nth=2");
await page.waitForTimeout(300);
await page.screenshot({ path: "docs/img/replay-failures.png" });

await page.click("button.chip:has-text('PostToolUseFailure')");
await page.click("button:has-text('Insights')");
await page.waitForTimeout(400);
await page.screenshot({ path: "docs/img/insights.png" });
await browser.close();
