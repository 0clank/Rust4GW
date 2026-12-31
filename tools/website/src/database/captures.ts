// Where the bosses with an elite skill are, and how sure it is that they are there.

import type { MapOf } from "../site/data";
import type { FoeRow } from "./model";

type Point = readonly [x: number, y: number];

/** How sure it is that a boss is there: always, only in a quest, or not each time. */
export type When = "always" | "quests" | "seldom";
export const COSTS: Record<When, number> = { always: 0, quests: 1, seldom: 3 };

export interface Capture {
  row: FoeRow;
  map: MapOf;
  /** In the X and Y of the map, if it is known. */
  at: Point | null;
  when: When;
  words: string;
}

/** A mission takes longer than a walk from an outpost. */
const MISSION = 1;
/** Nobody has written down where on the map it is. Some of them only talk there, such as Palawa Joko in most places. */
const UNKNOWN = 2;
export const effortOf = ({ map, at, when }: Pick<Capture, "map" | "at" | "when">) => COSTS[when] + (map.what === "area" ? 0 : MISSION) + (at ? 0 : UNKNOWN);

/** Where a boss can be found, one place for each map, the surest one. */
export function capturesOf(row: FoeRow, maps: ReadonlyMap<number, MapOf>, isHard: boolean): Capture[] {
  const found = new Map<number, Capture>();
  const add = (id: number, at: Point | null, when: When, words: string) => {
    const map = maps.get(id);
    const known = found.get(id);
    if (map && (!known || COSTS[when] < COSTS[known.when])) found.set(id, { row, map, at, when, words });
  };
  for (const { map, x, y, hardOnly, seldom, when } of row.foe.about) {
    if (hardOnly && !isHard) continue;
    // "not during a quest" is there at all other times
    const isInQuest = when.some((it) => !it.startsWith("not "));
    add(map, [x, y], seldom ? "seldom" : isInQuest ? "quests" : "always", when.length > 0 ? when.join(", ") : seldom ? "not each time" : "always there");
  }
  for (const [map, , , x, y] of row.foe.spots) if (!found.has(map)) add(map, [x, y], "always", "was recorded there");
  // Without a place in a list or a recording, the wiki still names the map
  if (found.size === 0) for (const map of row.where.maps) add(map, null, "always", "somewhere on it");
  return [...found.values()];
}
