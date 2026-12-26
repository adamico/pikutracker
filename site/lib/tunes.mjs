import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "./source.mjs";

const TUNES = join(SITE, "tunes");
const SAMPLE_RATE = 22050;

function loopComment(ogg, name) {
  const [, samples] = ogg.toString("latin1").match(new RegExp(`${name}=(\\d+)`)) ?? [];
  return samples && Number(samples) / SAMPLE_RATE;
}

function lastGranule(ogg) {
  return Number(ogg.readBigInt64LE(ogg.lastIndexOf("OggS") + 6)) / SAMPLE_RATE;
}

export function readTunes() {
  return readdirSync(TUNES).sort().map((name) => {
    const folder = join(TUNES, name);
    const ogg = readFileSync(join(folder, "tune.ogg"));
    const loopStart = loopComment(ogg, "LOOPSTART");
    return {
      ...JSON.parse(readFileSync(join(folder, "about.json"), "utf8")),
      name,
      folder,
      seconds: lastGranule(ogg),
      loop: loopStart === undefined ? undefined : { start: loopStart, end: loopStart + loopComment(ogg, "LOOPLENGTH") },
    };
  });
}
