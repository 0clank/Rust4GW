// Plays the known teams on the maps that can be vanquished in the simulation, for the vanquish guide, the team finder and the database.
//
//   npm run measure                plays what is missing on all maps, for hours, and sums it up
//   npm run measure -- 239 198     only these maps
//   npm run measure -- --missions  plays all missions in both modes instead, and with numbers only these
//   npm run measure -- --players   plays all builds for the player with the same heroes instead
//   npm run measure -- --heat      plays all teams once on all maps and missions in both modes, for the heatmaps
//   npm run measure -- --sum       only sums up what is there
//
// What it played is kept in logs/measured, so that it can stop and go on. Delete that folder after a change of the simulation.
// The sums go to src/measured, and those belong into git.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { readDatabase, readGroups } from "../../server/database";
import { readFacts } from "../../server/facts";
import { programIn } from "../../server/simulate";
import type { Experiments } from "../../src/build-editor/experiments";
import experiments from "../../src/build-editor/experiments.json";
import { Game } from "../../src/build-editor/numbers";
import { MODES, type Mode } from "../../src/build-editor/team";
import { packed, type HeatOfMap } from "../../src/heat/heat";
import { better } from "../../src/measured/results";
import { loadMissions, loadOverview, type MeasuredMission, type MeasuredPlayer, type Overview, type Players } from "../../src/measured/measured";
import presets from "../../src/build-editor/presets.json";
import type { Presets } from "../../src/build-editor/presets";
import type { Line } from "../../src/build-editor/runs";
import { candidates, mostOn, playerBuilds, smaller, type Candidate, type PlayerBuild, type Worth } from "../../src/measured/known";
import { isCleared, keptOf, sumOfFoes, sumOfMap, sumOfMission, sumOfTeam, type Kept, type PlayedTeam } from "../../src/measured/sums";
import type { Known } from "../../src/team-finder/known";
import { teamsFor } from "../../src/team-finder/teams";

const home = join(process.cwd(), "../..");
const RAW = join(home, "logs/measured");
/** All teams play once, the better half three times, and the best ones ten times. */
const ROUNDS = [
  { teams: Number.POSITIVE_INFINITY, runs: 1 },
  { teams: 24, runs: 3 },
  { teams: 8, runs: 10 },
];

const folderOf = (map: number, mode: Mode) => join(RAW, mode === "hard" ? String(map) : `${map}-${mode}`);
const fileOf = (map: number, key: string, mode: Mode) => join(folderOf(map, mode), `${key}.jsonl`);
function played(map: number, key: string, mode: Mode = "hard"): Kept[] {
  const file = fileOf(map, key, mode);
  return existsSync(file) ? readFileSync(file, "utf8").split("\n").filter(Boolean).map((it) => JSON.parse(it) as Kept) : [];
}

/** Its first `runs` runs, of which only the missing ones are played. */
async function play(game: Game, map: number, { key, team }: Candidate, runs: number, mode: Mode = "hard"): Promise<Kept[]> {
  const before = played(map, key, mode);
  if (before.length >= runs) return before;
  mkdirSync(folderOf(map, mode), { recursive: true });
  const party = join(folderOf(map, mode), `${key}.party.json`);
  writeFileSync(party, JSON.stringify(game.partyFile(team)));
  const orders = ["simulate", String(map), "--runs", String(runs - before.length), "--seed", String(before.length + 1), "--party", party, "--json", ...(mode === "normal" ? ["--normal"] : [])];
  const program = spawn(programIn(home), orders, { cwd: home, stdio: ["ignore", "pipe", "pipe"] });
  let why = "";
  program.stderr.on("data", (part) => (why = `${why}${part}`.slice(-2_000)));
  const ended = new Promise<number | null>((resolve, reject) => program.on("error", reject).on("close", resolve));
  const all = [...before];
  for await (const text of createInterface({ input: program.stdout })) {
    const line = JSON.parse(text) as Line;
    if (line.is === "run") all.push(keptOf(line));
  }
  const code = await ended;
  if (code !== 0 || all.length < runs) throw new Error(`${key} on ${map}: ${why || `ended with ${code}`}`);
  const file = fileOf(map, key, mode);
  writeFileSync(`${file}.new`, all.map((it) => `${JSON.stringify(it)}\n`).join(""));
  renameSync(`${file}.new`, file);
  return all;
}

const mean = (all: number[]) => all.reduce((sum, it) => sum + it, 0) / Math.max(1, all.length);
/** The better one is lower: cleared more often, then fewer foes left, then fewer deaths. */
const rank = (runs: Kept[]) => mean(runs.map((it) => (isCleared(it) ? 0 : 1_000 + (it.mission ? 0 : it.left)) + it.members.reduce((sum, { deaths }) => sum + deaths, 0) / 10));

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

/** Known teams of all sizes that a map of this repository is for. */
const SIZES = [4, 6];

// Builds for the player

/** Whoever plays with these heroes clears most maps, so that the player is what differs. */
const HEROES = "7-hero-heroic-mesmerway-minions";
/** Wajjun Bazaar, and Morostav Trail: weak players lose there, see experiments.json. */
const TRIED_ON = [239, 205];
/** For each class: all of them on the first map, and the better ones on both. */
const PLAYER_ROUNDS = [
  { builds: Number.POSITIVE_INFINITY, runs: 1, maps: 1 },
  { builds: 8, runs: 3, maps: 2 },
  { builds: 3, runs: 8, maps: 2 },
];
const playerKey = (key: string) => `player-${key}`;

const teamsWith = (game: Game, map: number): (Candidate & { build: PlayerBuild })[] => {
  const all = candidates(game, presets as unknown as Presets, experiments as unknown as Experiments, map);
  const { team } = all.find((it) => it.key === HEROES)!;
  return playerBuilds(game, presets as unknown as Presets, experiments as unknown as Experiments).map((build) => ({
    key: playerKey(build.key),
    build,
    team: { ...team, members: [build.member, ...team.members.slice(1)] },
  }));
};
const runsOf = (key: string) => TRIED_ON.flatMap((map) => played(map, key));

async function playPlayers(game: Game) {
  const teams = TRIED_ON.map((map) => teamsWith(game, map));
  for (const { builds, runs, maps } of PLAYER_ROUNDS) {
    const classes = Map.groupBy(teams[0]!, (it) => it.build.member.profession);
    const chosen = new Set(
      [...classes.values()].flatMap((all) =>
        all
          .map(({ key }) => ({ key, rank: rank(runsOf(key)) }))
          .sort((a, b) => a.rank - b.rank)
          .slice(0, builds)
          .map((it) => it.key),
      ),
    );
    const orders = teams.slice(0, maps).flatMap((all, at) => all.filter((it) => chosen.has(it.key)).map((team) => ({ map: TRIED_ON[at]!, team })));
    await inParallel(orders, async ({ map, team }) => void (await play(game, map, team, runs)));
    console.log(`players: ${orders.length} times ${runs} runs`);
  }
}

function sumOfPlayers(game: Game, slugs: ReadonlyMap<number, string>): Players {
  const builds = teamsWith(game, TRIED_ON[0]!)
    .map(({ key, build, team }): MeasuredPlayer => {
      const { runs, cleared, deaths, seconds, left } = sumOfTeam({ key, name: team.name, classes: [], runs: runsOf(key) });
      return { key: build.key, profession: build.member.profession, runs, cleared, deaths, seconds, left };
    })
    .filter((it) => it.runs > 0)
    .sort((a, b) => a.profession.localeCompare(b.profession) || better(a, b) || a.key.localeCompare(b.key));
  return { maps: TRIED_ON.map((it) => slugs.get(it) ?? String(it)), builds };
}

/** Those that have played, with what they did. */
const readTeams = (map: number, teams: Candidate[], mode: Mode = "hard"): PlayedTeam[] =>
  teams.map(({ key, team, from }) => ({
    key,
    name: team.name,
    classes: team.members.map((it) => it.profession),
    from,
    runs: played(map, key, mode),
  }));

const save = (name: string, content: unknown) => writeFileSync(join(home, "tools/website/src/measured", name), `${JSON.stringify(content)}\n`);

/** All known teams in one place, and the better ones more often. */
async function playRounds(game: Game, map: number, all: Candidate[], mode: Mode = "hard") {
  const start = Date.now();
  let teams = all;
  for (const { teams: first, runs } of ROUNDS) {
    const results = new Map<string, number>();
    await inParallel(teams.slice(0, first), async (it) => {
      results.set(it.key, rank(await play(game, map, it, runs, mode)));
    });
    teams = teams.filter((it) => results.has(it.key)).sort((a, b) => results.get(a.key)! - results.get(b.key)!);
  }
  console.log(`${map}, ${mode}: ${Math.round((Date.now() - start) / 1000)} s, best: ${teams.slice(0, 3).map((it) => it.key).join(", ")}`);
}

/** In a small party are those whom the overview of the maps has for this size. */
async function playMissions(game: Game, wanted: number[], onlySums: boolean) {
  const known: Known = { game, presets: presets as unknown as Presets, experiments: experiments as unknown as Experiments, overview: await loadOverview(), players: null };
  const { maps } = (await readDatabase(home)).maps;
  // Those that were played on another computer stay as they are
  const before = await loadMissions();
  const done: MeasuredMission[] = [];
  for (const place of game.facts.maps.filter((it) => it.isMission)) {
    for (const mode of MODES) {
      const teams = teamsFor(known, place, mode);
      if (!onlySums && (wanted.length === 0 || wanted.includes(place.id))) await playRounds(game, place.id, teams, mode);
      const slug = maps.find((it) => it.id === place.id)?.slug ?? String(place.id);
      const sum = sumOfMission({ map: place.id, slug, mode, party: mostOn(place) }, readTeams(place.id, teams, mode));
      const kept = sum.runs > 0 ? sum : before.find((it) => it.map === place.id && it.mode === mode);
      if (kept) done.push(kept);
    }
  }
  save("missions.json", done);
}

/** Each known team once, in both modes. With all runs of the best teams, the map would mostly show where those go. */
async function playHeat(game: Game, wanted: number[], onlySums: boolean) {
  const known: Known = { game, presets: presets as unknown as Presets, experiments: experiments as unknown as Experiments, overview: await loadOverview(), players: null };
  const { maps } = (await readDatabase(home)).maps;
  const places = game.facts.maps.filter((it) => !it.farm && (wanted.length === 0 || wanted.includes(it.id)));
  for (const mode of [...MODES].reverse()) {
    for (const place of places.filter((it) => it.modes[mode].foes.length > 0)) {
      const teams = teamsFor(known, place, mode);
      const start = Date.now();
      if (!onlySums) await inParallel(teams, async (it) => void (await play(game, place.id, it, 1, mode)));
      const runs = teams.flatMap(({ key }) => played(place.id, key, mode).slice(0, 1));
      if (runs.length === 0) continue;
      const file = `heat/${maps.find((it) => it.id === place.id)?.slug ?? place.id}.json`;
      const path = join(home, "tools/website/src/measured", file);
      const before = existsSync(path) ? (JSON.parse(readFileSync(path, "utf8")) as HeatOfMap) : {};
      save(file, { ...before, [mode]: packed(runs) } satisfies HeatOfMap);
      console.log(`${place.name}, ${mode}: ${runs.length} runs in ${Math.round((Date.now() - start) / 1000)} s`);
    }
  }
}

async function main() {
  const words = process.argv.slice(2);
  const onlySums = words.includes("--sum");
  const wanted = words.filter((it) => !it.startsWith("--")).map(Number);
  const game = new Game(await readFacts(home, "server"));
  if (words.includes("--heat")) return playHeat(game, wanted, onlySums);
  if (words.includes("--missions")) return playMissions(game, wanted, onlySums);
  const places = game.facts.maps.filter((it) => !it.isMission && !it.farm && it.modes.hard);
  const maps = places.map((it) => it.id);
  const sizes = new Map(places.map((it) => [it.id, mostOn(it)]));
  const most = (map: number) => sizes.get(map)!;
  // The small parties are made of the large ones, by what those did
  const large = maps.filter((it) => most(it) === 8);
  const order = [...large, ...maps.filter((it) => most(it) < 8)].filter((it) => wanted.length === 0 || wanted.includes(it));
  const teamsOn = (map: number) =>
    candidates(game, presets as unknown as Presets, experiments as unknown as Experiments, map).map((it) =>
      smaller(it, most(map), most(map) < 8 ? worthOf(it.key, it.team.members.length, large) : []),
    );
  const isPlayers = words.includes("--players");
  if (isPlayers) await playPlayers(game);
  for (const map of onlySums || isPlayers ? [] : order) await playRounds(game, map, teamsOn(map));

  const [groups, { maps: known }] = await Promise.all([readGroups(home), readDatabase(home)]);
  const slugs = new Map(known.maps.map((it) => [it.id, it.slug]));
  const nameOf = (skill: number) => game.skillName(skill);
  const done = maps.flatMap((map) => {
    const teams = readTeams(map, teamsOn(map)).filter((it) => it.runs.length > 0);
    return teams.length > 0 ? [{ map, slug: slugs.get(map) ?? String(map), teams }] : [];
  });
  const all = candidates(game, presets as unknown as Presets, experiments as unknown as Experiments, large[0]!);
  const small = SIZES.map((size) => [size, Object.fromEntries(all.flatMap((it) => smaller(it, size, worthOf(it.key, it.team.members.length, large)).from ?? []).map((it) => [it.key, it.members]))]);
  const overview: Overview = { maps: {}, smaller: Object.fromEntries(small), foes: sumOfFoes(done, nameOf) };
  for (const { map, slug, teams } of done) {
    const sum = sumOfMap(map, most(map), teams, groups.get(map) ?? [], nameOf);
    save(`maps/${slug}.json`, sum);
    overview.maps[slug] = { runs: sum.runs, party: sum.party, isPart: sum.isPart, best: sum.teams[0]! };
  }
  save("overview.json", overview);
  const players = sumOfPlayers(game, slugs);
  if (players.builds.length > 0) save("players.json", players);
}

await main();
