// The best teams overall, whatever the map: teams of the same size are compared on all maps for as many people. On each map the best one has
// 100 points, and whoever needs twice as long has 50. What a death and a failed run cost is in measured/results.ts.

import type { GameMap } from "../build-editor/facts";
import { newMember, type Mode, type Team } from "../build-editor/team";
import { mostOn } from "../measured/known";
import { costOfAll, mean, type Result } from "../measured/results";
import { textOf } from "../site/same";
import { LEAST_RUNS, type Placed } from "./leaderboard";

export const SIZES = [8, 6, 4] as const;
export type Size = (typeof SIZES)[number];
const sizeFor = (people: number): Size => (people <= 4 ? 4 : people <= 6 ? 6 : 8);
export const sizeOf = ({ members }: { members: readonly unknown[] }) => sizeFor(members.length);
export const sizeOfPlace = (place: Pick<GameMap, "party">) => sizeFor(mostOn(place));

/** Nobody can clear a map of which a part is missing. Missions and farms are won in another way. */
export const isForAll = ({ farm, isMission, onlyPart }: GameMap) => !farm && !isMission && !onlyPart;

/** One of the lists. */
export interface Overall {
  size: Size;
  /** Only the heroes count: the player has no skills and no gear, so that all heroes have the same one. */
  isBare: boolean;
  mode: Mode;
}

const nobody = () => newMember(null, "You", "ritualist");
/** The same heroes with a player who brings nothing. */
export const bare = (team: Team): Team => ({ ...team, members: [nobody(), ...team.members.slice(1)] });
const plays = ({ name: _, ...it }: Team["members"][number]) => textOf(it);
export const isBare = ({ members: [player] }: Pick<Team, "members">) => player !== undefined && plays(player) === plays(nobody());

/** A map says something once so many teams have played there. */
const LEAST_TEAMS = 3;

function middle(all: number[]): number {
  const sorted = [...all].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] ?? 0;
}

/** The points of all teams on one map, by their ids. Nothing if it is too early to compare them. */
export function pointsOn(results: ReadonlyMap<string, Result>): Map<string, number> | null {
  const all = [...results];
  const usual = middle(all.flatMap(([, it]) => it.seconds ?? []));
  if (all.length < LEAST_TEAMS || usual === 0) return null;
  const costs = all.map(([id, result]) => ({ id, runs: result.runs, cost: Math.max(1, costOfAll(result, usual)) }));
  // One lucky run is not what the others have to reach
  const sure = costs.filter((it) => it.runs >= LEAST_RUNS);
  const best = Math.min(...(sure.length > 0 ? sure : costs).map((it) => it.cost));
  return new Map(costs.map(({ id, cost }) => [id, Math.min(100, (100 * best) / cost)]));
}

/** What a team did on one of the maps. */
export interface OnMap {
  map: number;
  points: number;
  result: Result;
}
export interface Score {
  id: string;
  points: number;
  /** Over all of its maps: how many runs there were, and the averages of the maps for everything else. */
  result: Result;
  on: OnMap[];
}

/** A team has to be known on half of the maps. */
export const leastMaps = (maps: number) => Math.ceil(maps / 2);

/** The best one first. A map on which a team has not played counts like its worst one, so that nobody gains by leaving out what is hard. */
export function ranked(maps: readonly { map: number; results: ReadonlyMap<string, Result> }[]): { maps: number[]; scores: Score[] } {
  const counting = maps.flatMap(({ map, results }) => {
    const points = pointsOn(results);
    return points ? [{ map, results, points }] : [];
  });
  const ids = new Set(counting.flatMap(({ results }) => [...results.keys()]));
  const scores = [...ids].flatMap((id): Score[] => {
    const on = counting.flatMap(({ map, results, points }) => (results.has(id) ? [{ map, points: points.get(id)!, result: results.get(id)! }] : []));
    if (on.length < leastMaps(counting.length)) return [];
    const own = on.map((it) => it.points);
    const missing = counting.length - on.length;
    const seconds = on.flatMap((it) => it.result.seconds ?? []);
    const sum = (of: "runs" | "cleared") => on.reduce((all, it) => all + it.result[of], 0);
    return [
      {
        id,
        points: (own.reduce((all, it) => all + it, 0) + missing * Math.min(...own)) / counting.length,
        result: { runs: sum("runs"), cleared: sum("cleared"), deaths: mean(on.map((it) => it.result.deaths)), seconds: seconds.length > 0 ? mean(seconds) : null, left: mean(on.map((it) => it.result.left)) },
        on,
      },
    ];
  });
  return { maps: counting.map((it) => it.map), scores: scores.sort((a, b) => b.points - a.points || b.result.runs - a.result.runs || (a.id < b.id ? -1 : 1)) };
}

/** A line of such a list. */
export type Ranked = Score & Pick<Placed, "members" | "isHelped" | "name" | "by" | "shared">;
export interface OverallBoard {
  /** Those that count so far, by their numbers. */
  maps: number[];
  ranked: Ranked[];
}
