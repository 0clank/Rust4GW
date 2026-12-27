// How dangerous a kind of foe is beside the others of its map.

import type { MeasuredFoe } from "./measured";

export interface Rank {
  /** The map where it killed the most, by its part of the address. */
  map: string;
  deaths: number;
  /** How many kinds killed more there. */
  before: number;
  /** The worst kinds of this map, and always this one too. */
  worst: [foe: string, deaths: number][];
}

export function rankOf(foes: Record<string, MeasuredFoe>, name: string, most: number): Rank | null {
  const [first] = foes[name]?.maps ?? [];
  if (!first) return null;
  const [map, deaths] = first;
  const all = Object.entries(foes)
    .flatMap(([foe, { maps }]): [string, number][] => maps.filter((it) => it[0] === map).map((it) => [foe, it[1]]))
    .sort((a, b) => b[1] - a[1] || Number(b[0] === name) - Number(a[0] === name) || a[0].localeCompare(b[0]));
  const before = all.findIndex((it) => it[0] === name);
  return { map, deaths, before, worst: before < most ? all.slice(0, most) : [...all.slice(0, most - 1), all[before]!] };
}

