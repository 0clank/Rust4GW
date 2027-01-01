// Where foes stand that drop something, and a way from one place to the next. The script that looks for solo farms and the page both use it.

import { wayBetween, type Grid } from "../route-planner/path.ts";
import type { Point } from "../route-planner/way.ts";

/** Foes that are this close to each other are one place to fight at. */
const TOGETHER = 1_200;
/** Places to fight at, one after the other. */
export const MOST_PLACES = 6;
/** So much of the way counts like nothing at all, so that one goes to many foes rather than to the nearest one. */
const SHORT = 2_000;

/** The real way is only looked for to so many places, those that are best in a straight line. */
const LIKELY = 5;

export interface Spot {
  at: Point;
  count: number;
}

export const away = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** The places with the most of them first. */
export function placesIn(spots: readonly Point[]): Spot[] {
  const left = [...spots];
  const places: Spot[] = [];
  while (left.length > 0) {
    const most = left.map((at) => ({ at, near: left.filter((it) => away(it, at) < TOGETHER) })).sort((a, b) => b.near.length - a.near.length)[0]!;
    places.push({ at: most.at, count: most.near.length });
    for (const it of most.near) left.splice(left.indexOf(it), 1);
  }
  return places;
}

export interface Walked {
  /** From corner to corner, without where it begins. */
  way: Point[];
  length: number;
}

/** Ways on one map. Each is only looked for once. */
export function walksOn(grid: Grid): (from: Point, to: Point) => Walked | null {
  const known = new Map<string, Walked | null>();
  return (from, to) => {
    const key = `${from} ${to}`;
    const before = known.get(key);
    if (before !== undefined) return before;
    const way = wayBetween(grid, from, to);
    const made = way && { way: way.length > 0 ? way : [to], length: way.reduce((sum, it, at) => sum + away(way[at - 1] ?? from, it), 0) };
    known.set(key, made);
    return made;
  };
}

/** The best ones of them from a place on, with the way there. Those that nobody can walk to are left out. */
function bestFrom(walk: ReturnType<typeof walksOn>, from: Point, places: readonly Spot[], worth: (spot: Spot, length: number) => number): { spot: Spot; way: Point[] }[] {
  const likely = places.map((spot) => ({ spot, worth: worth(spot, away(from, spot.at)) })).sort((a, b) => b.worth - a.worth).slice(0, LIKELY);
  return likely
    .flatMap(({ spot }) => {
      const there = walk(from, spot.at);
      return there ? [{ spot, way: there.way, worth: worth(spot, there.length) }] : [];
    })
    .sort((a, b) => b.worth - a.worth);
}

export const nearestTo = (walk: ReturnType<typeof walksOn>, from: Point, places: readonly Spot[]): Spot[] => bestFrom(walk, from, places, (_, length) => -length).map((it) => it.spot);

/** From `start` to one place and always on to where the most of them are for the way there. Each part ends at a place. */
export function roundOf(walk: ReturnType<typeof walksOn>, start: Point, places: readonly Spot[], first: Spot): Point[][] {
  const parts: Point[][] = [];
  let left: readonly Spot[] = places;
  let at = start;
  let next = bestFrom(walk, start, [first], () => 0)[0];
  while (next) {
    const { spot, way } = next;
    parts.push(way.map(([x, y]) => [Math.round(x), Math.round(y)]));
    if (parts.length === MOST_PLACES) break;
    left = left.filter((it) => it !== spot);
    at = spot.at;
    next = bestFrom(walk, at, left, ({ count }, length) => count / (length + SHORT))[0];
  }
  return parts;
}
