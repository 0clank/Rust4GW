// Whole continents: their names, and the ground of all their maps beside each other.

import { useEffect, useMemo, useState } from "react";
import { around, type Area, type Point } from "./board";
import type { MapOf, Outline } from "./data";
import { loadOutlines } from "./load";

/** The keys are those of the map viewer. */
export const CONTINENTS: [key: string, name: string][] = [
  ["tyria", "Tyria"],
  ["cantha", "Cantha"],
  ["elona", "Elona"],
  ["torment", "Realm of Torment"],
  ["mists", "The Mists"],
];
export const nameOfContinent = (key: string | null) => CONTINENTS.find(([it]) => it === key)?.[1] ?? "other places";

/** A map of a continent with its ground, and where it lies there. */
export interface Lying {
  map: MapOf;
  ground: Outline;
  at: [east: number, north: number];
}

export interface Continent {
  lying: ReadonlyMap<number, Lying>;
  area: Area;
}

const NOWHERE: Area = { west: 0, south: 0, east: 1, north: 1 };

/** The maps of a continent, once their ground is there. Without a key nothing is loaded. */
export function useContinent(key: string | null, maps: readonly MapOf[]): Continent | null {
  const [grounds, setGrounds] = useState<{ key: string; all: Partial<Record<number, Outline>> } | null>(null);
  useEffect(() => {
    if (key === null) return;
    let isGone = false;
    loadOutlines(key).then((all) => isGone || setGrounds({ key, all }), () => isGone || setGrounds({ key, all: {} }));
    return () => {
      isGone = true;
    };
  }, [key]);
  return useMemo(() => {
    if (key === null || grounds?.key !== key) return null;
    const lying = new Map<number, Lying>();
    for (const map of maps) {
      const ground = grounds.all[map.id];
      if (map.continent === key && map.at && ground) lying.set(map.id, { map, ground, at: map.at });
    }
    return { lying, area: around([...lying.values()].map(areaOf)) ?? NOWHERE };
  }, [grounds, key]);
}

/** Where a map is on its continent. */
export const areaOf = ({ ground: { west, south, east, north }, at: [right, up] }: Lying): Area => ({ west: west + right, south: south + up, east: east + right, north: north + up });

/** For `land` of a map part. */
export const landOf = (key: string, { lying }: Continent) => ({ map: key, within: [...lying.values()].map(({ ground, at }) => ({ path: ground.path, at })) });

/** A point of a map in the X and Y of its continent. */
export const inContinent = ({ at: [right, up] }: Pick<Lying, "at">, [x, y]: Point): Point => [x + right, y + up];
export const middleOf = ({ ground }: Lying): Point => [(ground.west + ground.east) / 2, (ground.south + ground.north) / 2];

export const LyingGround = ({ of, kind = "" }: { of: Lying; kind?: string }) => (
  <path className={`ground ${kind}`} transform={`translate(${of.at[0]} ${of.at[1]})`} d={of.ground.path} />
);
