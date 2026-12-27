// Plays the known teams on the maps that can be vanquished in the simulation, for the vanquish guide, the team finder and the database.
//
//   npm run measure                plays what is missing on all maps, for hours, and sums it up
//   npm run measure -- 239 198     only these maps
//   npm run measure -- --sum       only sums up what is there
//
// What it played is kept in logs/measured, so that it can stop and go on. Delete that folder after a change of the simulation.
// The sums go to src/measured, and those belong into git.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { readDatabase } from "../../server/database";
import { readFacts } from "../../server/facts";
import { programIn } from "../../server/simulate";
import type { Experiments } from "../../src/build-editor/experiments";
import experiments from "../../src/build-editor/experiments.json";
import { Game } from "../../src/build-editor/numbers";
import type { Overview } from "../../src/measured/measured";
import presets from "../../src/build-editor/presets.json";
import type { Presets } from "../../src/build-editor/presets";
import type { Line, OfSkill } from "../../src/build-editor/runs";
import { candidates, mostOn, smaller, type Candidate, type Worth } from "../../src/measured/known";
import { sumOfFoes, sumOfMap, type Kept, type PlayedTeam } from "./sums";
import { groupsOf } from "./groups";

const home = join(process.cwd(), "../..");
const RAW = join(home, "logs/measured");
/** All teams play once, the better half three times, and the best ones ten times. */
const ROUNDS = [
  { teams: Number.POSITIVE_INFINITY, runs: 1 },
  { teams: 24, runs: 3 },
  { teams: 8, runs: 10 },
];

const pointsOf = (skills: Record<string, OfSkill>, what: (it: OfSkill) => number) => Object.values(skills).reduce((sum, it) => sum + what(it), 0);

/** Without all that only a page about one run shows. */
function kept(line: Extract<Line, { is: "run" }>): Kept {
  const { seed, error, seconds, killed, left, members, fights, kinds, shrines, looks } = line;
  return {
    seed,
    error,
    seconds,
    killed,
    left,
    wipes: shrines.length,
    members: members.map((it) => ({
      deaths: it.deaths,
      damage: pointsOf(it.skills, (skill) => skill.damage + skill.worn_down),
      healing: pointsOf(it.skills, (skill) => skill.healing),
    })),
    fights: fights.map(({ from, to, at, deaths, taken }) => ({ from, to, at, taken, deaths })),
    kinds: kinds.map(({ name, to_party, kills, skills }) => ({
      name,
      to_party,
      kills,
      skills: Object.fromEntries(Object.entries(skills).map(([id, it]) => [id, it.damage + it.worn_down])),
    })),
    way: looks.at.map(([x, y]) => [Math.round(x), Math.round(y)]),
  };
}

const fileOf = (map: number, key: string) => join(RAW, String(map), `${key}.jsonl`);
function played(map: number, key: string): Kept[] {
  const file = fileOf(map, key);
  return existsSync(file) ? readFileSync(file, "utf8").split("\n").filter(Boolean).map((it) => JSON.parse(it) as Kept) : [];
}

/** Its first `runs` runs, of which only the missing ones are played. */
async function play(game: Game, map: number, { key, team }: Candidate, runs: number): Promise<Kept[]> {
  const before = played(map, key);
  if (before.length >= runs) return before;
  mkdirSync(join(RAW, String(map)), { recursive: true });
  const party = join(RAW, String(map), `${key}.party.json`);
  writeFileSync(party, JSON.stringify(game.partyFile(team)));
  const orders = ["simulate", String(map), "--runs", String(runs - before.length), "--seed", String(before.length + 1), "--party", party, "--json"];
  const program = spawn(programIn(home), orders, { cwd: home, stdio: ["ignore", "pipe", "pipe"] });
  let why = "";
  program.stderr.on("data", (part) => (why = `${why}${part}`.slice(-2_000)));
  const ended = new Promise<number | null>((resolve, reject) => program.on("error", reject).on("close", resolve));
  const all = [...before];
  for await (const text of createInterface({ input: program.stdout })) {
    const line = JSON.parse(text) as Line;
    if (line.is === "run") all.push(kept(line));
  }
  const code = await ended;
  if (code !== 0 || all.length < runs) throw new Error(`${key} on ${map}: ${why || `ended with ${code}`}`);
  const file = fileOf(map, key);
  writeFileSync(`${file}.new`, all.map((it) => `${JSON.stringify(it)}\n`).join(""));
  renameSync(`${file}.new`, file);
  return all;
}

const mean = (all: number[]) => all.reduce((sum, it) => sum + it, 0) / Math.max(1, all.length);
/** The better one is lower: cleared more often, then fewer foes left, then fewer deaths. */
const rank = (runs: Kept[]) => mean(runs.map((it) => (it.error === null && it.left === 0 ? 0 : 1_000 + it.left) + it.members.reduce((sum, { deaths }) => sum + deaths, 0) / 10));

async function inParallel<T>(all: T[], work: (it: T) => Promise<void>): Promise<void> {
  const left = [...all];
  const worker = async () => {
    for (let next = left.shift(); next !== undefined; next = left.shift()) await work(next);
  };
  await Promise.all(Array.from({ length: Math.min(all.length, availableParallelism()) }, worker));
}

/** What each member of each team did on the maps for eight. */
function worthOf(key: string, members: number, maps: number[]): Worth[] {
  const runs = maps.flatMap((map) => played(map, key));
  return Array.from({ length: members }, (_, at) => ({
    damage: mean(runs.map((it) => it.members[at]?.damage ?? 0)),
    healing: mean(runs.map((it) => it.members[at]?.healing ?? 0)),
  }));
}

/** Those that have played, with what they did. */
const readTeams = (map: number, teams: Candidate[], nameOf: (skill: number) => string): PlayedTeam[] =>
  teams.map(({ key, team, from }) => ({
    key,
    name: team.name,
    classes: team.members.map((it) => it.profession),
    skills: [...new Set(team.members.flatMap((it) => it.skills))].filter((it) => it !== 0).map(nameOf),
    from,
    runs: played(map, key),
  }));

const save = (name: string, content: unknown) => writeFileSync(join(home, "tools/website/src/measured", name), `${JSON.stringify(content)}\n`);

async function main() {
  const words = process.argv.slice(2);
  const onlySums = words.includes("--sum");
  const wanted = words.filter((it) => it !== "--sum").map(Number);
  const game = new Game(await readFacts(home, "server"));
  const maps = game.facts.maps.filter((it) => !it.isMission && !it.farm && it.modes.hard).map((it) => it.id);
  // The small parties are made of the large ones, by what those did
  const large = maps.filter((it) => mostOn(it) === 8);
  const order = [...large, ...maps.filter((it) => mostOn(it) < 8)].filter((it) => wanted.length === 0 || wanted.includes(it));
  const teamsOn = (map: number) =>
    candidates(game, presets as unknown as Presets, experiments as unknown as Experiments, map).map((it) =>
      smaller(it, mostOn(map), mostOn(map) < 8 ? worthOf(it.key, it.team.members.length, large) : []),
    );
  for (const map of onlySums ? [] : order) {
    const start = Date.now();
    let teams = teamsOn(map);
    for (const { teams: most, runs } of ROUNDS) {
      const results = new Map<string, number>();
      await inParallel(teams.slice(0, most), async (it) => {
        results.set(it.key, rank(await play(game, map, it, runs)));
      });
      teams = teams.filter((it) => results.has(it.key)).sort((a, b) => results.get(a.key)! - results.get(b.key)!);
    }
    console.log(`${map}: ${Math.round((Date.now() - start) / 1000)} s, best: ${teams.slice(0, 3).map((it) => it.key).join(", ")}`);
  }

  const [groups, { maps: known }] = await Promise.all([groupsOf(home), readDatabase(home)]);
  const slugs = new Map(known.maps.map((it) => [it.id, it.slug]));
  const nameOf = (skill: number) => game.skillName(skill);
  const done = maps.flatMap((map) => {
    const teams = readTeams(map, teamsOn(map), nameOf).filter((it) => it.runs.length > 0);
    return teams.length > 0 ? [{ map, slug: slugs.get(map) ?? String(map), teams }] : [];
  });
  const overview: Overview = { maps: {}, foes: sumOfFoes(done, nameOf) };
  for (const { map, slug, teams } of done) {
    const sum = sumOfMap(map, mostOn(map), teams, groups.get(map) ?? [], nameOf);
    save(`maps/${slug}.json`, sum);
    overview.maps[slug] = { runs: sum.runs, party: sum.party, isPart: sum.isPart, best: sum.teams[0]! };
  }
  save("overview.json", overview);
}

await main();
