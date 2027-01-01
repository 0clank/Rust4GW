// Looks for solo farms of what Nicholas the Traveler wants, and writes them to src/nick/solo.json. Wherever foes that drop it were recorded,
// each general build goes there alone from the nearest outpost, in normal mode.
//
//   npm run nick                    all of them, which takes about an hour
//   npm run nick -- "Vermin Hide"   only this item, and the others stay

import { execFile } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { gunzipSync } from "node:zlib";
import { readFacts } from "../../server/facts";
import { programIn } from "../../server/simulate";
import { Game } from "../../src/build-editor/numbers";
import { loadPresets, memberFrom, type BuildPreset } from "../../src/build-editor/presets";
import { isSuccess, type Line, type Run } from "../../src/build-editor/runs";
import { newTeam, type Team } from "../../src/build-editor/team";
import { farmedFor } from "../../src/nick/made";
import type { Solo } from "../../src/nick/solo";
import { nearestTo, placesIn, roundOf, walksOn, type Spot } from "../../src/nick/spots";
import { WISHES } from "../../src/nick/weeks";
import { gridOf } from "../../src/route-planner/path";
import { toBot, type Point, type Step } from "../../src/route-planner/way";
import type { Entrance, Floor, FoeOf, Foes, MapOf, Npcs } from "../../src/site/data";

const home = join(process.cwd(), "../..");
const RESULTS = "src/nick/solo.json";
/** Of each item the maps with the shortest ways. */
const MOST_MAPS = 3;
/** With each of the nearest places as the first one. */
const FIRST_PLACES = 2;
/** So many builds play again after the first round, and each of them so often. */
const CHOSEN = 12;
const RUNS = 6;
/** With other seeds, so that nobody is only lucky. */
const LAST_RUNS = 20;
const LAST_SEED = 1_001;
const LEAST_LIVED = 0.8;
/** Seconds from the end of a run to the next one. */
const BETWEEN = 30;
/** Of different professions. */
const MOST_SOLOS = 3;
const MOST_BYTES = 400_000_000;

const load = <T,>(name: string): T => JSON.parse(gunzipSync(readFileSync(`prepared/${name}.json.gz`)).toString()) as T;
const game = new Game(await readFacts(home, "server"));
const { maps } = load<{ maps: MapOf[] }>("maps");
const { foes } = load<Foes>("foes");
const { npcs } = load<Npcs>("npcs");
// Those for teams are for heroes, who have somebody to help
const builds = (await loadPresets()).builds.filter((it) => !it.page.startsWith("Build:Team"));
const folder = mkdtempSync(join(tmpdir(), "nick-"));

const recordedOn = (foe: FoeOf, map: number): Point[] => foe.spots.filter((spot) => spot[0] === map).map((spot) => [spot[3], spot[4]]);

/** Who drops it on a map and where they stand, without names that somebody else there has who does not drop it. */
function droppersOn(item: string, map: number): { names: ReadonlySet<string>; spots: Point[] } {
  const [names, others, spots] = [new Set<string>(), new Set<string>(), [] as Point[]];
  for (const foe of foes) {
    const own = recordedOn(foe, map);
    if (own.length === 0) continue;
    const drops = foe.drops.some(([name]) => name === item);
    (drops ? names : others).add(foe.name);
    if (drops) spots.push(...own);
  }
  return { names: new Set([...names].filter((it) => !others.has(it))), spots };
}

interface Trip {
  map: MapOf;
  entrance: Entrance;
  walk: ReturnType<typeof walksOn>;
  names: ReadonlySet<string>;
  places: Spot[];
}

const stepsOf = ({ entrance, walk, places }: Trip, first: Spot): Step[] =>
  roundOf(walk, entrance.back, places, first).map((way) => ({ name: "", parts: way.map((at) => ({ do: "fight", at })) }));

const teamOf = (build: BuildPreset, map: number): Team => ({ ...newTeam(game.basics), members: [memberFrom(game, build.build)], map, mode: "normal" });

let files = 0;
async function play(build: BuildPreset, { map, entrance }: Trip, steps: Step[], runs: number, seed: number): Promise<Run[]> {
  const team = teamOf(build, map.id);
  const { bot } = toBot(game, { name: "Nick", map: map.id, mode: "normal", from: entrance.outpost, steps, isStill: false, team }, entrance);
  const [partyFile, botFile] = [join(folder, `party-${++files}.json`), join(folder, `bot-${files}.json`)];
  writeFileSync(partyFile, JSON.stringify(game.partyFile(team)));
  writeFileSync(botFile, JSON.stringify(bot));
  const orders = ["simulate", String(map.id), "--runs", String(runs), "--seed", String(seed), "--party", partyFile, "--bot", botFile, "--json", "--normal"];
  try {
    const { stdout } = await promisify(execFile)(programIn(home), orders, { cwd: home, maxBuffer: MOST_BYTES });
    return stdout.split("\n").filter(Boolean).map((it) => JSON.parse(it) as Line).filter((it) => it.is === "run");
  } finally {
    rmSync(partyFile);
    rmSync(botFile);
  }
}

interface Score {
  lived: number;
  /** In all runs that went well. */
  foes: number;
  seconds: number;
}

/** How each run stood after each of the steps. A run that ended before did not get there. */
function scoresOf(runs: readonly Run[], steps: readonly Step[], names: ReadonlySet<string>): Score[] {
  const scores = steps.map(() => ({ lived: 0, foes: 0, seconds: 0 }));
  for (const run of runs) {
    // The first action leaves the outpost, and then each part is one
    let action = 1;
    for (const [at, { parts }] of steps.entries()) {
      action += parts.length;
      const next = run.actions.find((it) => it[1] === action + 1)?.[0];
      const end = next ?? (isSuccess(run) && at === steps.length - 1 ? run.seconds * 1000 : null);
      if (end === null) break;
      scores[at]!.lived += 1;
      scores[at]!.seconds += end / 1000;
      scores[at]!.foes += run.foes.filter((it) => it.died !== null && it.died <= end && names.has(run.kinds[it.kind]!.name)).length;
    }
  }
  return scores;
}

/** Foes in a minute, and nothing for those who die too often. */
const worth = ({ lived, foes: killed, seconds }: Score, runs: number) => (lived >= LEAST_LIVED * runs ? (60 * killed) / (seconds + BETWEEN * runs) : 0);

/** As many at once as the computer has cores. */
async function each<In, Out>(all: readonly In[], work: (it: In) => Promise<Out>): Promise<Out[]> {
  const made: Out[] = [];
  const left = all.entries();
  await Promise.all(Array.from({ length: availableParallelism() }, async () => {
    for (const [at, it] of left) made[at] = await work(it);
  }));
  return made;
}

function tripsOf(item: string): Trip[] {
  const wanted = new Set(foes.filter((it) => it.drops.some(([name]) => name === item)).flatMap((it) => it.spots.map((spot) => spot[0])));
  const all = maps.filter((it) => wanted.has(it.id) && it.from?.length).flatMap((map): (Trip & { length: number })[] => {
    if (!existsSync(`prepared/floors-${map.id}.json.gz`)) return [];
    const walk = walksOn(gridOf(load<Floor>(`floors-${map.id}`)));
    const { names, spots } = droppersOn(item, map.id);
    const places = placesIn(spots);
    const from = map.from!
      .map((entrance) => ({ entrance, length: Math.min(...places.map((it) => (walk(entrance.back, it.at)?.length ?? Infinity) + 3_000 / it.count)) }))
      .sort((a, b) => a.length - b.length)[0]!;
    return from.length < Infinity ? [{ map, walk, names, places, ...from }] : [];
  });
  return all.sort((a, b) => a.length - b.length).slice(0, MOST_MAPS);
}

interface Found {
  build: BuildPreset;
  trip: Trip;
  steps: Step[];
  worth: number;
}

async function solosOf(item: string): Promise<Solo[]> {
  const found: Found[] = [];
  for (const trip of tripsOf(item)) {
    for (const first of nearestTo(trip.walk, trip.entrance.back, trip.places).slice(0, FIRST_PLACES)) {
      const steps = stepsOf(trip, first);
      const best = (runs: Run[], count: number) => scoresOf(runs, steps, trip.names).map((it, at) => ({ worth: worth(it, count), at })).sort((a, b) => b.worth - a.worth)[0]!;
      const once = await each(builds, async (build) => ({ build, ...best(await play(build, trip, steps, 1, 1), 1) }));
      const good = once.filter((it) => it.worth > 0).sort((a, b) => b.worth - a.worth).slice(0, CHOSEN);
      const often = await each(good, async ({ build }) => ({ build, ...best(await play(build, trip, steps, RUNS, 2), RUNS) }));
      for (const { build, worth: own, at } of often) if (own > 0) found.push({ build, trip, steps: steps.slice(0, at + 1), worth: own });
      console.log(`  ${trip.map.name} from ${trip.entrance.name}, ${Math.round(first.at[0])} ${Math.round(first.at[1])}: ${good.length} of ${builds.length}, then ${often.filter((it) => it.worth > 0).length}`);
    }
  }
  const solos: Solo[] = [];
  for (const { build, trip, steps } of found.sort((a, b) => b.worth - a.worth)) {
    if (solos.length === MOST_SOLOS) break;
    if (solos.some((it) => it.profession === build.build.profession)) continue;
    const runs = await play(build, trip, steps, LAST_RUNS, LAST_SEED);
    const score = scoresOf(runs, steps, trip.names).at(-1)!;
    if (worth(score, runs.length) === 0) continue;
    solos.push({
      map: trip.map.id,
      outpost: trip.entrance.outpost,
      profession: build.build.profession,
      name: build.name,
      page: build.page,
      steps: steps.map((it) => it.parts.flatMap((part) => (part.do === "fight" ? [part.at] : []))),
      runs: runs.length,
      lived: score.lived,
      foes: Math.round((10 * score.foes) / score.lived) / 10,
      seconds: Math.round(score.seconds / score.lived),
    });
  }
  return solos;
}

const asked = process.argv.slice(2);
const items = asked.length > 0 ? asked : [...new Set(WISHES.map((it) => farmedFor(it.item, foes, npcs).item))];
for (const item of items) {
  if (!foes.some((it) => it.spots.length > 0 && it.drops.some(([name]) => name === item))) continue;
  console.log(item);
  const solos = await solosOf(item);
  for (const it of solos) console.log(`  => ${it.name}, ${it.lived} of ${it.runs}, ${it.foes} foes in ${it.seconds} s`);
  const results = existsSync(RESULTS) ? (JSON.parse(readFileSync(RESULTS, "utf8")) as Record<string, Solo[]>) : {};
  if (solos.length > 0) results[item] = solos;
  else delete results[item];
  const sorted = Object.entries(results).sort(([a], [b]) => a.localeCompare(b, "en"));
  writeFileSync(RESULTS, `{\n${sorted.map(([name, own]) => ` ${JSON.stringify(name)}: [\n${own.map((it) => `  ${JSON.stringify(it)}`).join(",\n")}\n ]`).join(",\n")}\n}\n`);
}
rmSync(folder, { recursive: true });
