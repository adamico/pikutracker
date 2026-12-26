import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parseArgs } from "node:util";
import { parseChangelog, parseManual } from "./lib/markdown.mjs";
import { changelogPage, frontPage, manualPage } from "./lib/pages.mjs";
import { SITE, release, workingTree } from "./lib/source.mjs";
import { readTunes } from "./lib/tunes.mjs";

const DIST = join(SITE, "dist");
const FONTS = {
  "atkinson-hyperlegible": ["400", "700"],
  "jetbrains-mono": ["400"],
};

const { values } = parseArgs({ options: { release: { type: "string" } } });
const source = values.release ? release(values.release) : workingTree();
const write = (path, contents) => writeFileSync(join(DIST, path), String(contents));

rmSync(DIST, { recursive: true, force: true });
for (const folder of ["images", "tunes", "fonts"]) mkdirSync(join(DIST, folder), { recursive: true });

for (const file of ["site.css", "player.js", "icon.svg", "fonts/pikutracker.woff2"]) cpSync(join(SITE, "src", file), join(DIST, file));
for (const [family, weights] of Object.entries(FONTS)) {
  const folder = join(SITE, "node_modules/@fontsource", family);
  for (const weight of weights) cpSync(join(folder, `files/${family}-latin-${weight}-normal.woff2`), join(DIST, `fonts/${family}-${weight}.woff2`));
  cpSync(join(folder, "LICENSE"), join(DIST, `fonts/${family}-LICENSE.txt`));
}
for (const path of source.images()) writeFileSync(join(DIST, "images", basename(path)), source.read(path));

const tunes = readTunes();
for (const { name, folder } of tunes) {
  cpSync(join(folder, "tune.ogg"), join(DIST, `tunes/${name}.ogg`));
  cpSync(join(folder, "tune.ptrk"), join(DIST, `tunes/${name}.ptrk`));
  cpSync(join(folder, "screen.png"), join(DIST, `tunes/${name}.png`));
}

const { version, ref } = source;
const manual = source.read("PIKUTRACKER_MANUAL.md").toString();
const [, screenshot] = manual.match(/!\[([^\]]*)\]\([^)]*song-chain-phrase\.png\)/);

write("index.html", frontPage({ version, tunes, screenshot }));
write("manual.html", manualPage({ version, ...parseManual(manual, ref) }));
write("changelog.html", changelogPage({ version, versions: parseChangelog(source.read("CHANGELOG.md").toString(), { ref, showUnreleased: !version }) }));
console.log(`dist/ describes ${version ?? "the working tree"}`);
