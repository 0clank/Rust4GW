// What a browser that wants to help should play: a place about which little is known, and there the teams that are worth a look.

import { and, desc, eq } from "drizzle-orm";
import { MODES, type Team } from "../src/build-editor/team.ts";
import { MOST_COUNTED, SERIES, LEAST_RUNS, type HelpAt, type Place, type Work } from "../src/leaderboard/leaderboard.ts";
import { mostOn } from "../src/measured/known.ts";
import { shortOf } from "../src/measured/links.ts";
import { better, NOTHING, type Result } from "../src/measured/results.ts";
import { changed, type Pool } from "../src/team-finder/change.ts";
import { EVERYTHING } from "../src/team-finder/have.ts";
import type { Known } from "../src/team-finder/known.ts";
import { teamsFor } from "../src/team-finder/teams.ts";
import { byPlace, idOfTeam, linesOf, sums, teamIn, testedTeam, type Sum } from "./leaderboard.ts";
import { ranksOfKnown } from "./known.ts";
import { missingOn, standings } from "./overall.ts";
import { OURS_ID } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { isShown } from "./store/shown.ts";
import { run, shared, user } from "./store/tables.ts";

/** The seeds of the pages that look for a good team, so that all of them go on with the same series. */
const FIRST = SERIES[1];
/** Runs that each of the best teams should have, by its rank. */
const WANTED = [
  { teams: 3, runs: 30 },
  { teams: 10, runs: 10 },
];
/** So many runs show whether a team is worth more of them. */
const FIRST_LOOK = 2;
/** Between two teams that are known, so many new ones get their first look. */
const NEW_ONES = 6;
/** Of teams that people share, and of those that are good in other places. */
const OTHERS = 10;
/** Of each of the best teams, so many changes are tried when nothing else is left. */
const CHANGES = 4;

/** Who gets more runs. Unlike `better`, it does not matter how many there are: else of teams that all lose, always another one would be next. */
function moreLikely({ teamId: a, result: one }: Sum, { teamId: b, result: other }: Sum): number {
  const rate = ({ cleared, runs }: Result) => cleared / runs;
  return rate(other) - rate(one) || one.left - other.left || one.deaths - other.deaths || (one.seconds ?? 0) - (other.seconds ?? 0) || (a < b ? -1 : 1);
}

/** What somebody plays right now, so that not everybody gets the same. */
export class HandedOut {
  readonly #until = new Map<string, number>();
  readonly #time: number;
  /** In milliseconds. Whoever has not sent it by then has closed the page. */
  constructor(time = 15 * 60_000) {
    this.#time = time;
  }
  take(key: string, now: number): boolean {
    if ((this.#until.get(key) ?? 0) > now) return false;
    for (const [other, until] of this.#until) if (until <= now) this.#until.delete(other);
    this.#until.set(key, now + this.#time);
    return true;
  }
  /** Of all whose key begins like this. */
  count(start: string, now: number): number {
    return [...this.#until].filter(([key, until]) => until > now && key.startsWith(start)).length;
  }
}

export interface Asking {
  store: Store;
  known: Known;
  version: string;
  out: HandedOut;
  /** Runs that it plays before it asks again. */
  runs: number;
  at: HelpAt;
  random?: () => number;
  now?: number;
}

/** Nobody can clear a map of which a part is missing, and a farm has its own team. */
const placesFor = ({ game }: Known, at: HelpAt): Place[] =>
  game.facts.maps
    .filter((it) => !it.farm && !it.onlyPart && (at !== "missions" || it.isMission))
    .flatMap(({ id, modes }) => MODES.filter((mode) => modes[mode]).map((mode): Place => ({ map: id, farm: null, mode })))
    .filter((it) => at === null || at === "missions" || (it.map === at.map && it.mode === at.mode));

export async function workFor({ store, known, version, out, runs, at, random = Math.random, now = Date.now() }: Asking): Promise<Work | null> {
  const { game } = known;
  const everything = await sums(store);
  const all = byPlace(everything);
  const nameOf = ({ map, mode }: Place) => `${map} ${mode}`;
  const playedIn = (place: Place) =>
    (all.get(nameOf(place)) ?? []).reduce((sum, it) => sum + (it.version === version ? it.result.runs : 0), 0) + out.count(`${nameOf(place)} `, now);
  const places = placesFor(known, at);
  // The one with the fewest runs, and any of those that have as few
  const [place] = places.map((it) => ({ it, runs: playedIn(it), chance: random() })).sort((a, b) => a.runs - b.runs || a.chance - b.chance).map(({ it }) => it);
  if (!place) return null;

  const sumsHere = all.get(nameOf(place)) ?? [];
  const jobs: Work["jobs"] = [];
  const seeds = new Map<string, Set<number>>();
  const rows = await store.select({ teamId: run.teamId, seed: run.seed }).from(run).where(and(eq(run.place, String(place.map)), eq(run.mode, place.mode), eq(run.version, version)));
  for (const { teamId, seed } of rows) seeds.set(teamId, (seeds.get(teamId) ?? new Set()).add(seed));
  const given = new Set<string>();
  /** The first runs that it does not have yet, until it has so many of them. */
  const add = (team: Team | null, wanted: number) => {
    if (!team || jobs.length >= runs) return;
    const id = idOfTeam(team);
    given.add(id);
    const has = seeds.get(id);
    for (let seed = FIRST; seed < FIRST + Math.min(wanted, MOST_COUNTED) && jobs.length < runs; seed++) {
      if (!has?.has(seed) && out.take(`${nameOf(place)} ${id} ${seed}`, now)) jobs.push({ team, seed });
    }
  };
  const read = async ({ teamId }: Sum) => teamIn(game, place, await testedTeam(store, teamId));

  // Those that were good before the simulation has changed
  const shown = linesOf(sumsHere, version);
  for (const it of shown.filter((it) => it.version !== version).slice(0, WANTED[1]!.teams)) if (jobs.length < runs) add(await read(it), LEAST_RUNS);

  // New ones: known teams, those that people share, and those that are good elsewhere. What is good elsewhere comes first, and then what we
  // have measured here
  const map = game.facts.maps.find((it) => it.id === place.map && !it.farm)!;
  const most = mostOn(map);
  const results = new Map([...all.values()].flat().map((it) => [it.teamId, it.result]));
  const ranks = (await ranksOfKnown()).get(place.map);
  const rankOf = ({ key }: { key: string }) => ranks?.get(key) ?? Number.MAX_SAFE_INTEGER;
  const knownTeams = teamsFor(known, map, place.mode).sort((a, b) => rankOf(a) - rankOf(b));
  const isSeen = new Set<string>();
  const fresh = [
    ...knownTeams.map(({ team }) => ({ ...team, name: shortOf(team.name) })),
    ...(await sharedTeams(store)),
    ...(await goodElsewhere(store, all, version, most)),
  ]
    .map((it) => {
      const team = teamIn(game, place, it);
      return team && team.members.length <= most ? { ...team, name: it.name } : null;
    })
    .filter((it): it is Team => {
      if (!it) return false;
      const id = idOfTeam(it);
      // The known teams are shared too
      if (isSeen.has(id)) return false;
      isSeen.add(id);
      return (seeds.get(id)?.size ?? 0) < FIRST_LOOK;
    });
  fresh.sort((a, b) => better(results.get(idOfTeam(a)) ?? NOTHING, results.get(idOfTeam(b)) ?? NOTHING));
  const look = (some: Team[]) => some.forEach((it) => void (given.has(idOfTeam(it)) || add(it, FIRST_LOOK)));
  look(fresh.slice(0, NEW_ONES));

  // Those that are good overall need enough runs on all maps
  const readAny = async (id: string) => teamIn(game, place, await testedTeam(store, id));
  for (const team of await missingOn(game, known, await standings(everything, known, version), place, readAny)) if (jobs.length < runs) add(teamIn(game, place, team), LEAST_RUNS);

  // The better ones play more
  const best = sumsHere.filter((it) => it.version === version).sort(moreLikely);
  for (const [rank, it] of best.entries()) {
    const wanted = WANTED.find(({ teams }) => rank < teams)?.runs;
    if (!wanted || jobs.length >= runs) break;
    add(await read(it), wanted);
  }
  look(fresh.slice(NEW_ONES));

  // Everybody has played enough, so something new
  const heroes = knownTeams.flatMap(({ team }) => team.members.slice(1).map((member) => ({ name: member.name, member })));
  const pool: Pool = { players: [], heroes };
  for (const it of best.slice(0, WANTED[0]!.teams)) {
    if (jobs.length >= runs) break;
    const team = await read(it);
    for (let tried = 0; team && tried < CHANGES; tried++) {
      const other = changed(game, team, pool, { have: EVERYTHING, mine: new Set(), canHave: () => true }, random);
      add(other && teamIn(game, place, other.team), FIRST_LOOK);
    }
  }
  return jobs.length > 0 ? { ...place, jobs } : null;
}

type Named = Pick<Team, "members" | "consumables" | "blessings" | "stones" | "titles" | "name">;

/** The newest ones, and those that came with the website only after all others. */
async function sharedTeams(store: Store): Promise<Named[]> {
  const rows = await store
    .select({ content: shared.content, name: shared.name })
    .from(shared)
    .innerJoin(user, eq(user.id, shared.userId))
    .where(and(eq(shared.kind, "team"), isShown))
    .orderBy(eq(shared.userId, OURS_ID), desc(shared.changedAt))
    .limit(OTHERS);
  return rows.map(({ content, name }) => ({ ...(content as Team), name }));
}

/** The best ones of each other place, for as many people. */
async function goodElsewhere(store: Store, all: ReadonlyMap<string, Sum[]>, version: string, most: number): Promise<Named[]> {
  const ids = new Set([...all.values()].flatMap((own) => linesOf(own, version).slice(0, 2).map((it) => it.teamId)));
  const teams = await Promise.all([...ids].slice(0, OTHERS * 2).map((it) => testedTeam(store, it)));
  return teams.filter((it) => (it as Team | null)?.members.length === most).map((it) => ({ ...(it as Team), name: "" }));
}
