import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { parseChangelog, parseManual } from "../lib/markdown.mjs";
import { SITE } from "../lib/source.mjs";
import { readTunes } from "../lib/tunes.mjs";

const DIST = join(SITE, "dist");
const pages = new Map(readdirSync(DIST).filter((file) => file.endsWith(".html")).map((file) => [file, readFileSync(join(DIST, file), "utf8")]));

test("the site has a front page, the manual and the changelog", () => {
  assert.deepEqual([...pages.keys()].sort(), ["changelog.html", "index.html", "manual.html"]);
});

test("every local link, picture and sound exists", () => {
  const missing = [];
  for (const [page, markup] of pages) {
    for (const [, address] of markup.matchAll(/ (?:href|src|data-audio)="([^"]*)"/g)) {
      if (/^https?:/.test(address)) continue;
      const [file, anchor] = address.split("#");
      const target = file || page;
      const found = existsSync(join(DIST, target)) && (!anchor || pages.get(target).includes(` id="${anchor}"`));
      if (!found) missing.push(`${page}: ${address}`);
    }
  }
  assert.deepEqual(missing, []);
});

test("every picture describes itself", () => {
  for (const [page, markup] of pages) {
    for (const [picture] of markup.matchAll(/<img [^>]*>/g)) assert.match(picture, / alt="[^"]+"/, page);
  }
});

test("each Tune's loop ends within its audio", () => {
  for (const { name, seconds, loop } of readTunes()) {
    assert.ok(seconds > 1, name);
    if (loop) assert.ok(loop.start < loop.end && loop.end <= seconds, name);
  }
});

test("a manual link to a missing section stops the build", () => {
  assert.throws(() => parseManual("## Install\n\n[Gone](#gone)", "main"), /#gone/);
});

test("a manual link to a repository file points at the version it describes", () => {
  const { body } = parseManual("[README](README.md)", "v1.2.3");
  assert.match(String(body), /blob\/v1\.2\.3\/README\.md/);
});

test("the changelog of a release leaves out empty and unreleased sections", () => {
  const markdown = "# Changelog\n\n## Unreleased\n\n- Later\n\n## 0.2.0\n\n- Now\n\n## 0.1.0\n";
  const names = (showUnreleased) => parseChangelog(markdown, { ref: "main", showUnreleased }).map(({ name }) => name);
  assert.deepEqual(names(false), ["0.2.0"]);
  assert.deepEqual(names(true), ["Unreleased", "0.2.0"]);
});
