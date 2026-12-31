// Which teams are the best on all maps together: src/leaderboard/overall.ts says how they are compared. It begins with what we have measured of
// the known teams, on maps in hard mode and in missions in both, and what visitors simulate takes the place of that once there is as much of it.

import type { Game } from "../src/build-editor/numbers.ts";
import { MODES, type Mode, type Team } from "../src/build-editor/team.ts";
import { isChecked, LEAST_RUNS, type Place, type Placed } from "../src/leaderboard/leaderboard.ts";
import { fieldOf, FIELDS, ranked, sizeOf, sizeOfPlace, SIZES, type Overall, type OverallBoard, type Score } from "../src/leaderboard/overall.ts";
import { shortOf } from "../src/measured/links.ts";
import { loadMeasured, loadMissions, type MeasuredPlace } from "../src/measured/measured.ts";
import type { Result } from "../src/measured/results.ts";
import type { Known } from "../src/team-finder/known.ts";
import { teamsFor } from "../src/team-finder/teams.ts";
import { aboutTeams, barsOf, byPlace, idOfTeam, linesOf, type About, type Sum } from "./leaderboard.ts";
import type { Store } from "./store/open.ts";

interface Measured {
  /** The known teams, by what the leaderboards call them. */
  teams: Map<string, { name: string; team: Team }>;
  /** What they did, by `placeOf`. */
  on: Map<string, Map<string, Result>>;
}
const placeOf = (map: number, mode: Mode) => `${map} ${mode}`;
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
  const maps = await Promise.all(Object.keys(known.overview?.maps ?? {}).map(loadMeasured));
  const places: (MeasuredPlace & { mode: Mode })[] = [...maps.flatMap((it) => (it ? [{ ...it, mode: "hard" as const }] : [])), ...(await loadMissions())];
  for (const { mode, ...measured } of places) {
    const place = known.game.facts.maps.find((it) => it.id === measured.map && !it.farm);
    if (!place || !fieldOf(place)) continue;
    const here = new Map<string, Result>();
    for (const { key, team } of teamsFor(known, place, mode)) {
      if (sizeOf(team) !== sizeOfPlace(place)) continue;
      const id = idOfTeam(team);
      if (!all.teams.has(id)) all.teams.set(id, { name: shortOf(team.name), team });
      const found = measured.teams.find((it) => it.key === key);
      // Two of them can be the same team, once it is made smaller
      if (found && found.runs > (here.get(id)?.runs ?? 0)) here.set(id, found);
    }
    all.on.set(placeOf(place.id, mode), here);
  }
  return all;
}

/** Our own runs of a mission, for its leaderboard. Those of maps are only among the best teams overall and in the team finder. */
export async function oursIn(known: Known): Promise<(place: Place) => Placed[]> {
  const { teams, on } = await measuredFor(known);
  const missions = new Set(known.game.facts.maps.filter((it) => fieldOf(it) === "missions").map((it) => it.id));
  return ({ map, farm, mode }) =>
    farm || !missions.has(map)
      ? []
      : [...(on.get(placeOf(map, mode)) ?? [])]
          .filter(([, { runs }]) => runs >= LEAST_RUNS)
          .map(([id, { runs, cleared, deaths, seconds, left }]) => {
            const { name, team } = teams.get(id)!;
            return { id, members: barsOf(team), isHelped: isHelped(team), name, by: null, shared: null, result: { runs, cleared, deaths, seconds, left }, checked: runs, isEarlier: false, isOurs: true };
          });
}
const isHelped = ({ consumables, stones }: Team) => consumables.length > 0 || stones.length > 0;

/** One of the lists. `hoped` also has what the server has not played again yet. */
export interface Standing extends Overall {
  sure: { maps: number[]; scores: Score[] };
  hoped: { maps: number[]; scores: Score[] };
}

/** `runs` are those of visitors: `sums` of leaderboard.ts. */
export async function standings(runs: readonly Sum[], known: Known, version: string): Promise<Standing[]> {
  const measured = await measuredFor(known);
  const all = byPlace(runs);
  const lists = FIELDS.flatMap((on) => MODES.flatMap((mode) => SIZES.map((size): Overall => ({ on, size, mode }))));
  return lists.map(({ on, size, mode }): Standing => {
    const maps = known.game.facts.maps
      .filter((it) => fieldOf(it) === on && it.modes[mode] && sizeOfPlace(it) === size)
      .map(({ id }) => {
        const before: ReadonlyMap<string, Result> = measured.on.get(placeOf(id, mode)) ?? new Map();
        const own = (all.get(placeOf(id, mode)) ?? []).filter((it) => sizeOf({ members: Array(it.people) }) === size);
        const isMore = ({ teamId, result }: Sum) => result.runs >= (before.get(teamId)?.runs ?? 0);
        const sure = new Map([...before, ...linesOf(own.filter(isChecked), version).filter(isMore).map((it) => [it.teamId, it.result] as const)]);
        const open = linesOf(own, version).filter((it) => !sure.has(it.teamId));
        return { map: id, sure, hoped: new Map([...sure, ...open.map((it) => [it.teamId, it.result] as const)]) };
      });
    const list = (of: "sure" | "hoped") => ranked(maps.map((it) => ({ map: it.map, results: it[of] })), on);
    return { on, size, mode, sure: list("sure"), hoped: list("hoped") };
  });
}

/** So many of each list are worth to be played on all maps, and to be played again by the server. */
const TOP = 10;
export const wantedIn = (all: readonly Standing[]): Set<string> => new Set(all.flatMap((it) => it.hoped.scores.slice(0, TOP).map(({ id }) => id)));

/** So many are shown. */
const MOST = 50;
export async function overallOf(store: Store | null, known: Known, all: readonly Standing[], { on, size, mode }: Overall): Promise<OverallBoard> {
  const { teams } = await measuredFor(known);
  const { maps, scores } = all.find((it) => it.on === on && it.size === size && it.mode === mode)!.sure;
  const shown = scores.slice(0, MOST);
  const others: ReadonlyMap<string, About> = store ? await aboutTeams(store, shown.flatMap(({ id }) => (teams.has(id) ? [] : [id]))) : new Map();
  const aboutOf = (id: string): Pick<Placed, "members" | "isHelped" | "name" | "by" | "shared"> | null => {
    const own = teams.get(id);
    if (own) return { members: barsOf(own.team), isHelped: isHelped(own.team), name: own.name, by: null, shared: null };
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

/** The teams of the list that have hardly played here. */
export async function missingOn(game: Game, known: Known, all: readonly Standing[], place: { map: number; mode: Team["mode"] }, teamOf: (id: string) => Promise<Team | null>): Promise<Team[]> {
  const map = game.facts.maps.find((it) => it.id === place.map && !it.farm);
  const list = map && all.find((it) => it.on === fieldOf(map) && it.mode === place.mode && it.size === sizeOfPlace(map));
  if (!list) return [];
  const { teams } = await measuredFor(known);
  const missing = list.hoped.scores.slice(0, TOP).filter((it) => !it.on.some((on) => on.map === place.map && on.result.runs >= LEAST_RUNS));
  const found = await Promise.all(missing.map(async ({ id }) => teams.get(id)?.team ?? teamOf(id)));
  return found.filter((it) => it !== null);
}
