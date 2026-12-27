// What a farm gives in an hour, from the recorded runs. A farm is a map that is vanquished in hard mode.

import { spotsIn } from "../database/model";
import { RARITIES, type Foes, type ItemOf, type MapOf, type Rarity, type RunOf } from "../site/data";

/** What one can be after. */
export const AFTER = ["gold", "coins", "foes", "item"] as const;
export type After = (typeof AFTER)[number];

export interface Farm {
  map: MapOf;
  runs: number;
  party: number;
  /** All of these are for one run, on average. */
  seconds: number;
  killed: number;
  coins: number;
  items: Record<Rarity, number>;
}

export interface Row {
  map: MapOf;
  /** Nothing if nobody has recorded a whole run. */
  farm: Farm | null;
  /** In an hour. Nothing without a run. */
  gold: number | null;
  coins: number | null;
  foes: number | null;
  /** Foes in one run that can drop the item, and in an hour. Nothing if no item is chosen. */
  droppers: number | null;
  item: number | null;
}

const HOUR = 3_600;
const mean = (all: number[]) => all.reduce((sum, it) => sum + it, 0) / all.length;

export function farmsOf(runs: readonly RunOf[], maps: ReadonlyMap<number, MapOf>): Farm[] {
  return [...Map.groupBy(runs, (it) => it.map)].flatMap(([id, own]) => {
    const map = maps.get(id);
    if (!map) return [];
    const of = (what: (run: RunOf) => number) => mean(own.map(what));
    return {
      map,
      runs: own.length,
      party: Math.max(...own.map((it) => it.party)),
      seconds: of((it) => it.seconds),
      killed: of((it) => it.killed),
      coins: of((it) => it.coins),
      items: Object.fromEntries(RARITIES.map((rarity) => [rarity, of((it) => it.items[rarity] ?? 0)])) as Record<Rarity, number>,
    };
  });
}

/** How many foes on each map can drop an item in hard mode. */
export function droppersOf(item: Pick<ItemOf, "name">, { foes }: Pick<Foes, "foes">): Map<number, number> {
  const found = new Map<number, number>();
  for (const foe of foes) {
    if (!foe.drops.some(([name]) => name === item.name)) continue;
    for (const [map] of spotsIn(foe, "hard")) found.set(map, (found.get(map) ?? 0) + 1);
  }
  return found;
}

/** All farms, and with an item only those with foes that can drop it, also where nobody has recorded a run. The best one is the first. */
export function rowsOf(farms: readonly Farm[], maps: ReadonlyMap<number, MapOf>, after: After, droppers: ReadonlyMap<number, number> | null): Row[] {
  const inHour = (farm: Farm, value: number) => (value / farm.seconds) * HOUR;
  const byMap = new Map(farms.map((it) => [it.map.id, it]));
  const wanted = droppers ? [...droppers.keys()].flatMap((it) => maps.get(it) ?? []) : farms.map((it) => it.map);
  const rows = wanted.map((map): Row => {
    const farm = byMap.get(map.id) ?? null;
    const here = droppers?.get(map.id) ?? null;
    return {
      map,
      farm,
      gold: farm && inHour(farm, farm.items.gold),
      coins: farm && inHour(farm, farm.coins),
      foes: farm && inHour(farm, farm.killed),
      droppers: here,
      item: farm && here !== null ? inHour(farm, here) : null,
    };
  });
  const value = (row: Row) => row[after] ?? -1;
  return rows.sort((a, b) => value(b) - value(a) || (b.droppers ?? 0) - (a.droppers ?? 0) || (b.foes ?? 0) - (a.foes ?? 0) || a.map.name.localeCompare(b.map.name));
}

/** The items that the most foes of a map can drop in hard mode. */
export function itemsOn(map: number, { foes }: Pick<Foes, "foes">): [name: string, foes: number][] {
  const found = new Map<string, number>();
  for (const foe of foes) {
    const here = spotsIn(foe, "hard").filter(([id]) => id === map).length;
    if (here > 0) for (const name of new Set(foe.drops.map(([name]) => name))) found.set(name, (found.get(name) ?? 0) + here);
  }
  return [...found].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}
