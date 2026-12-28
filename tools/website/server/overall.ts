// Which teams are the best on all maps together: src/leaderboard/overall.ts says how they are compared. It begins with what we have measured of
// the known teams in hard mode, and what visitors simulate takes the place of that once there is as much of it.

import type { Game } from "../src/build-editor/numbers.ts";
import { MODES, type Team } from "../src/build-editor/team.ts";
import { isChecked, LEAST_RUNS, type Placed } from "../src/leaderboard/leaderboard.ts";
import { bare, isForAll, ranked, sizeOf, sizeOfPlace, SIZES, type Overall, type OverallBoard, type Score } from "../src/leaderboard/overall.ts";
import { shortOf } from "../src/measured/links.ts";
import { loadHeroes, loadMeasured } from "../src/measured/measured.ts";
import type { Result } from "../src/measured/results.ts";
import type { Known } from "../src/team-finder/known.ts";
import { teamsFor } from "../src/team-finder/teams.ts";
import { aboutTeams, barsOf, byPlace, idOfTeam, linesOf, type About, type Sum } from "./leaderboard.ts";
import type { Store } from "./store/open.ts";

interface Measured {
  /** The known teams, and their heroes alone, by what the leaderboards call them. */
  teams: Map<string, { name: string; team: Team; isBare: boolean }>;
  /** What they did in hard mode, by the numbers of the maps. */
  on: Map<number, Map<string, Result>>;
}
const read = new WeakMap<Known, Promise<Measured>>();
export function measuredFor(known: Known): Promise<Measured> {
  const before = read.get(known);
  if (before) return before;
  const made = measure(known);
  read.set(known, made);
  return made;
}

async function measure(known: Known): Promise<Measured> {
  const all: Measured = { teams: new Map(), on: new Map() };
  const heroes = await loadHeroes();
  for (const slug of Object.keys(known.overview?.maps ?? {})) {
    const measured = await loadMeasured(slug);
    const place = known.game.facts.maps.find((it) => it.id === measured?.map && !it.farm);
    if (!measured || !place || !isForAll(place)) continue;
    const here = new Map<string, Result>();
    const add = (name: string, team: Team, isBare: boolean, found: Result | undefined) => {
      const id = idOfTeam(team);
      if (!all.teams.has(id)) all.teams.set(id, { name, team, isBare });
      // Two of them can be the same team, once it is made smaller
      if (found && found.runs > (here.get(id)?.runs ?? 0)) here.set(id, found);
    };
    for (const { key, team } of teamsFor(known, place, "hard")) {
      if (sizeOf(team) !== sizeOfPlace(place)) continue;
      const own = (some: readonly (Result & { key: string })[] | undefined) => some?.find((it) => it.key === key);
      add(shortOf(team.name), team, false, own(measured.teams));
      add(shortOf(team.name), bare(team), true, own(heroes?.[slug]));
    }
    all.on.set(place.id, here);
  }
  return all;
}

/** One of the lists. `hoped` also has what the server has not played again yet. */
export interface Standing extends Overall {
  sure: { maps: number[]; scores: Score[] };
  hoped: { maps: number[]; scores: Score[] };
}

/** `runs` are those of visitors: `sums` of leaderboard.ts. */
export async function standings(runs: readonly Sum[], known: Known, version: string): Promise<Standing[]> {
  const measured = await measuredFor(known);
  const all = byPlace(runs);
  const places = known.game.facts.maps.filter(isForAll);
  return MODES.flatMap((mode) =>
    SIZES.flatMap((size) =>
      [false, true].map((isBare): Standing => {
        const maps = places
          .filter((it) => it.modes[mode] && sizeOfPlace(it) === size)
          .map(({ id }) => {
            const before = new Map([...(mode === "hard" ? (measured.on.get(id) ?? []) : [])].filter(([team]) => measured.teams.get(team)!.isBare === isBare));
            const own = (all.get(`${id} ${mode}`) ?? []).filter((it) => it.isBare === isBare && sizeOf({ members: Array(it.people) }) === size);
            const isMore = ({ teamId, result }: Sum) => result.runs >= (before.get(teamId)?.runs ?? 0);
            const sure = new Map([...before, ...linesOf(own.filter(isChecked), version).filter(isMore).map((it) => [it.teamId, it.result] as const)]);
            const open = linesOf(own, version).filter((it) => !sure.has(it.teamId));
            return { map: id, sure, hoped: new Map([...sure, ...open.map((it) => [it.teamId, it.result] as const)]) };
          });
        const list = (of: "sure" | "hoped") => ranked(maps.map((it) => ({ map: it.map, results: it[of] })));
        return { size, isBare, mode, sure: list("sure"), hoped: list("hoped") };
      }),
    ),
  );
}

/** So many of each list are worth to be played on all maps, and to be played again by the server. */
const TOP = 10;
export const wantedIn = (all: readonly Standing[]): Set<string> => new Set(all.flatMap((it) => it.hoped.scores.slice(0, TOP).map(({ id }) => id)));

/** So many are shown. */
const MOST = 50;
export async function overallOf(store: Store | null, known: Known, all: readonly Standing[], { size, isBare, mode }: Overall): Promise<OverallBoard> {
  const { teams } = await measuredFor(known);
  const { maps, scores } = all.find((it) => it.size === size && it.isBare === isBare && it.mode === mode)!.sure;
  const shown = scores.slice(0, MOST);
  const others: ReadonlyMap<string, About> = store ? await aboutTeams(store, shown.flatMap(({ id }) => (teams.has(id) ? [] : [id]))) : new Map();
  const aboutOf = (id: string): Pick<Placed, "members" | "isHelped" | "name" | "by" | "shared"> | null => {
    const own = teams.get(id);
    if (own) return { members: barsOf(own.team), isHelped: own.team.consumables.length > 0 || own.team.stones.length > 0, name: own.name, by: null, shared: null };
    const it = others.get(id);
    return it ? { members: it.members, isHelped: it.isHelped, name: it.shared?.name ?? null, by: it.shared?.by ?? null, shared: it.shared?.id ?? null } : null;
  };
  return {
    maps,
    ranked: shown.flatMap((it) => {
      const about = aboutOf(it.id);
      return about ? [{ ...it, ...about }] : [];
    }),
  };
}

/** Teams that are good overall and have hardly played here: those of the lists, and of the best ones the heroes alone. */
export async function missingOn(game: Game, known: Known, all: readonly Standing[], place: { map: number; mode: Team["mode"] }, teamOf: (id: string) => Promise<Team | null>): Promise<Team[]> {
  const map = game.facts.maps.find((it) => it.id === place.map && !it.farm);
  if (!map || !isForAll(map)) return [];
  const { teams } = await measuredFor(known);
  const lists = all.filter((it) => it.mode === place.mode && it.size === sizeOfPlace(map));
  const has = new Set(lists.flatMap((it) => it.hoped.scores.filter((one) => one.on.some((on) => on.map === place.map && on.result.runs >= LEAST_RUNS)).map((one) => one.id)));
  const read = async (id: string) => teams.get(id)?.team ?? (await teamOf(id));
  const found: Team[] = [];
  for (const { isBare, hoped } of lists) {
    for (const { id } of hoped.scores.slice(0, TOP)) {
      const team = await read(id);
      if (!team) continue;
      if (!has.has(id)) found.push(team);
      if (!isBare && !has.has(idOfTeam(bare(team)))) found.push(bare(team));
    }
  }
  return found;
}
