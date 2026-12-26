import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { after, before, test } from "node:test";
import { serve } from "../serve.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");

let server;
let browser;

before(async () => {
  server = await serve(0);
  browser = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });
});

after(async () => {
  await browser.close();
  server.close();
});

const address = (page) => `http://127.0.0.1:${server.address().port}/${page}`;

test("a Tune plays, moves its bar and stops", async () => {
  const page = await browser.newPage();
  await page.goto(address("index.html"));
  const player = page.locator(".player").first();
  const button = player.locator("button");
  const position = () => player.locator("progress").evaluate((bar) => bar.value);

  await button.click();
  await player.getByText("Stop").waitFor();
  await page.waitForFunction(() => document.querySelector(".player progress").value > 0);
  await button.click();

  assert.equal(await button.textContent(), "Play");
  assert.equal(await position(), 0);
});

test("a Tune that can't be fetched says so", async () => {
  const page = await browser.newPage();
  await page.route("**/*.ogg", (route) => route.abort());
  await page.goto(address("index.html"));
  await page.locator(".player button").first().click();
  await page.getByText("can't play this .ogg file").waitFor();
});

test("no page scrolls sideways on a phone", async () => {
  const page = await browser.newPage({ viewport: { width: 360, height: 740 } });
  for (const file of ["index.html", "manual.html", "changelog.html"]) {
    await page.goto(address(file));
    const [content, screen] = await page.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
    assert.equal(content, screen, file);
  }
});
