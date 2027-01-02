// Plays the whole campaign with a new character of each class on both sides, and writes how each went to src/campaign-simulator/results.
//
//   npm run campaign                    all of them, which takes about 12 minutes on 4 cores
//   npm run campaign -- luxon monk      only those of the Luxons or only monks, or both as here. The others stay

import { execFile } from "node:child_process";
import { writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { programIn } from "../../server/simulate";
import { fileOf, FIRST } from "../../src/campaign-simulator/first";
import { BEGINNERS, NOTHING, orderFor, SIDES, sumOf, withLine } from "../../src/campaign-simulator/story";

const home = join(process.cwd(), "../..");
const RESULTS = "src/campaign-simulator/results";
const MERCENARIES = "src/campaign-simulator/mercenaries.json";
const MOST_BYTES = 50_000_000;

const asked = process.argv.slice(2);
const wantedOf = <T extends string>(all: readonly T[]) => (all.some((it) => asked.includes(it)) ? all.filter((it) => asked.includes(it)) : all);
const stories = wantedOf(SIDES).flatMap((side) => wantedOf(BEGINNERS).map((profession) => ({ ...FIRST, side, profession })));

const left = stories.values();
await Promise.all(
  // One core stays free for the rest of the computer
  Array.from({ length: Math.max(1, availableParallelism() - 1) }, async () => {
    for (const wanted of left) {
      const { stdout } = await promisify(execFile)(programIn(home), orderFor(wanted, join(process.cwd(), MERCENARIES)), { cwd: home, maxBuffer: MOST_BYTES });
      const { steps, played, isOver } = stdout.split("\n").filter(Boolean).reduce(withLine, NOTHING);
      if (!isOver) throw new Error(`${wanted.side} ${wanted.profession} did not come to an end`);
      // One step in each line, so that a change can be read
      const lines = (all: readonly unknown[]) => `[\n${all.map((it) => `  ${JSON.stringify(it)}`).join(",\n")}\n ]`;
      writeFileSync(join(RESULTS, fileOf(wanted)), `{\n "steps": ${lines(steps)},\n "played": ${lines(played)}\n}\n`);
      const { seconds, level, deaths, defeats, failed } = sumOf(played);
      console.log(wanted.side, wanted.profession, JSON.stringify({ seconds, level, deaths, defeats, failed: failed.map((it) => it.index) }));
    }
  }),
);
