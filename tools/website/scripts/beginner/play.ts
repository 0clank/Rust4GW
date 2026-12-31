// Plays the teams for beginners with each class as the player, and writes how they did to src/beginner/results.json.
//
//   npm run beginner            all of them, which takes about half an hour
//   npm run beginner -- first   only this team, and the results of the others stay

import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { readFacts } from "../../server/facts";
import { programIn } from "../../server/simulate";
import { teamOf } from "../../src/beginner/made";
import { PLACES, sumOf, type Result, type Results } from "../../src/beginner/results";
import { PLAYERS, TEAMS, type TeamKey } from "../../src/beginner/teams";
import { Game } from "../../src/build-editor/numbers";
import { deathsIn, isSuccess, type Line } from "../../src/build-editor/runs";

const home = join(process.cwd(), "../..");
const RESULTS = "src/beginner/results.json";
/** For each class at each place. */
const RUNS: Record<TeamKey, number> = { early: 1, first: 2, next: 2 };
/** The strongest team also plays in hard mode, in the areas and with these. */
const IN_HARD_MODE = { key: "next", classes: ["warrior", "elementalist"] } as const;
const MOST_BYTES = 200_000_000;

const game = new Game(await readFacts(home, "server"));
const classes = Object.keys(PLAYERS);
const asked = process.argv.slice(2);
const keys = (Object.keys(TEAMS) as TeamKey[]).filter((it) => asked.length === 0 || asked.includes(it));
const folder = mkdtempSync(join(tmpdir(), "beginner-"));

async function play(key: TeamKey, profession: string, map: number, runs: number, mode: "normal" | "hard"): Promise<Result> {
  const party = join(folder, `${key}-${profession}.json`);
  writeFileSync(party, JSON.stringify(game.partyFile(teamOf(game, key, profession))));
  const orders = ["simulate", String(map), "--runs", String(runs), "--seed", "1", "--party", party, "--json", ...(mode === "normal" ? ["--normal"] : [])];
  const { stdout } = await promisify(execFile)(programIn(home), orders, { cwd: home, maxBuffer: MOST_BYTES });
  const played = stdout.split("\n").filter(Boolean).map((it) => JSON.parse(it) as Line).filter((it) => it.is === "run");
  const result = { runs: played.length, won: played.filter(isSuccess).length, deaths: played.reduce((sum, it) => sum + deathsIn(it), 0) };
  console.log(key, mode, map, profession, JSON.stringify(result));
  return result;
}

const normal = keys.flatMap((key) => PLACES.flatMap(({ map }) => classes.map((profession) => ({ key, map, profession, mode: "normal" as const, runs: RUNS[key] }))));
const hard = keys.includes(IN_HARD_MODE.key)
  ? PLACES.filter((it) => !it.isMission).flatMap(({ map }) => IN_HARD_MODE.classes.map((profession) => ({ key: IN_HARD_MODE.key, map, profession, mode: "hard" as const, runs: 1 })))
  : [];

// As many at once as the computer has cores
const all = [...normal, ...hard];
const played: Result[] = [];
const left = all.entries();
await Promise.all(
  Array.from({ length: availableParallelism() }, async () => {
    for (const [at, { key, map, profession, mode, runs }] of left) played[at] = await play(key, profession, map, runs, mode);
  }),
);
rmSync(folder, { recursive: true });

const results = JSON.parse(readFileSync(RESULTS, "utf8")) as Results;
for (const key of keys) results.normal[key] = {};
normal.forEach(({ key, map, profession }, at) => ((results.normal[key][map] ??= {})[profession] = played[at]!));
if (hard.length > 0) results.hard = sumOf(played.slice(normal.length));
writeFileSync(RESULTS, `${JSON.stringify(results, null, 1)}\n`);
