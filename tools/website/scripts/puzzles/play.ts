// Shows that each puzzle fight can be solved: plays our team for it, and writes how long it took to src/puzzles/solved.json.
//
//   npm run puzzles                          all of them, in a minute. After a change of the puzzles, and now and then after changes of the simulation
//   npm run puzzles -- alone                 only this one
//   npm run puzzles -- --search alone 5      looks for a better team for five minutes: search.ts

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readFacts } from "../../server/facts";
import { Game } from "../../src/build-editor/numbers";
import { readTeam } from "../../src/build-editor/team";
import { wrongWith } from "../../src/contest/rules";
import { PUZZLES, type Puzzle } from "../../src/puzzles/puzzles";
import { isSolved, scoreOf } from "../../src/puzzles/season";
import type { Solved } from "../../src/puzzles/solved";
import { FIGHTS, fightOf, fightsFile } from "./fights";
import { playPuzzle, search, type Played } from "./search";

const SOLUTIONS = "scripts/puzzles/solutions.json";
const RESULTS = "src/puzzles/solved.json";
/** Runs with other luck. A team that only just solves it would not any more after a small change of the simulation. */
const MORE = { runs: 40, seed: 101 };

const home = join(process.cwd(), "../..");
const game = new Game(await readFacts(home, "server"));
const words = process.argv.slice(2);
const isSearch = words.includes("--search");
const wanted = PUZZLES.filter((it) => words.every((word) => !/^[a-z]/.test(word)) || words.includes(it.slug));
const minutes = Number(words.find((it) => /^\d/.test(it)) ?? 1);

const read = <T>(file: string): Record<string, T> => (existsSync(file) ? (JSON.parse(readFileSync(file, "utf8")) as Record<string, T>) : {});
const write = (file: string, all: Record<string, unknown>, indent?: number) => {
  const ordered = Object.fromEntries(PUZZLES.flatMap(({ slug }) => (slug in all ? [[slug, all[slug]]] : [])));
  writeFileSync(file, `${JSON.stringify(ordered, null, indent)}\n`);
};
const solutions = read<unknown>(SOLUTIONS);
const solved = read<Solved>(RESULTS);

const tell = (runs: Played) => `${runs.map((it) => (it.isCleared ? it.seconds : "lost")).join(", ")} s, ${scoreOf(runs).deaths} deaths`;

async function prove(puzzle: Puzzle): Promise<boolean> {
  const team = readTeam(game.basics, solutions[puzzle.slug]);
  const wrong = team ? wrongWith(game, team, puzzle.rules) : ["There is no team for it"];
  if (!team || wrong.length > 0) return console.error(`${puzzle.slug}: ${wrong.join(", ")}`), false;
  const played = await playPuzzle(home, game, puzzle, team);
  const more = await playPuzzle(home, game, puzzle, team, MORE.runs, MORE.seed);
  console.log(`${puzzle.slug}: ${tell(played)}. With other luck won ${scoreOf(more).won} of ${MORE.runs}`);
  const { seconds, deaths, ...score } = scoreOf(played);
  if (!isSolved(score)) return false;
  solved[puzzle.slug] = { seconds, deaths };
  return true;
}

let failed = 0;
for (const puzzle of wanted) {
  if (isSearch) {
    const best = await search(home, game, puzzle, readTeam(game.basics, solutions[puzzle.slug]), minutes);
    if (best) solutions[puzzle.slug] = best.team;
    write(SOLUTIONS, solutions);
  }
  if (!(await prove(puzzle))) failed++;
}
write(RESULTS, solved, 1);
const teams = PUZZLES.map((it) => [it, readTeam(game.basics, solutions[it.slug])] as const);
writeFileSync(FIGHTS, fightsFile(teams.flatMap(([puzzle, team]) => (team ? [fightOf(game, puzzle, team)] : []))));
if (failed > 0) {
  console.error(`${failed} of ${wanted.length} are not solved`);
  process.exitCode = 1;
}
