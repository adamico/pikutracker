import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const REPOSITORY = "https://github.com/adamico/pikutracker";
export const SITE = fileURLToPath(new URL("..", import.meta.url));

const ROOT = join(SITE, "..");
const IMAGES = "docs/images";

const git = (...args) => execFileSync("git", args, { cwd: ROOT, maxBuffer: 64 * 1024 * 1024 });

export function workingTree() {
  return {
    version: undefined,
    ref: "main",
    read: (path) => readFileSync(join(ROOT, path)),
    images: () => readdirSync(join(ROOT, IMAGES)).map((name) => `${IMAGES}/${name}`),
  };
}

export function release(tag) {
  return {
    version: tag.replace(/^v/, ""),
    ref: tag,
    read: (path) => git("show", `${tag}:${path}`),
    images: () => git("ls-tree", "--name-only", tag, `${IMAGES}/`).toString().trim().split("\n"),
  };
}
