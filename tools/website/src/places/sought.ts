// What the map viewer shows of one item, foe, pet or NPC: all places of it, by map and in the colors of their kinds.

import type { Foes, ItemOf, MapOf, NpcOf, Npcs, PetOf, Pets } from "../site/data";
import type { Mode } from "../site/now";
import { namesOf, onMaps, spotsIn, type OnMap } from "../database/model";

export interface Spot {
  map: number;
  x: number;
  y: number;
  /** Such as "level 26". */
  words: string;
}

/** Dots of one color with a name. */
export interface Kind {
  key: string;
  name: string;
  color: string;
  spots: Spot[];
  /** The part of the address of a foe. */
  foe?: string;
  /** Few enough to have their names on the map. */
  isNamed?: boolean;
}

export interface Sought {
  kinds: Kind[];
  /** Where it was recorded, or is about by a list of bosses. */
  on: OnMap[];
  /** Maps that only the wiki names. */
  named: MapOf[];
  /** The names of those that have no map here. */
  others: string[];
}

export const FIRST = "#ff8f79";
export const GOLD = "#e9b949";
export const ACCENT = "#6fd6bb";
const BOSS = "#ffffff";
const COLORS = [FIRST, "#ffbf4d", "#8fc3ff", "#7fe39a", "#d99bf0", "#f3ee7a", "#6fe0e0", "#ff9fcf"];
/** All kinds after those. */
const REST = "#c3bad3";

type Maps = ReadonlyMap<number, MapOf>;

function withMaps(kinds: Kind[], maps: Maps, places: Iterable<{ name: string; map: number | null }>): Sought {
  const on = onMaps(maps, kinds.flatMap((it) => it.spots.map(({ map }) => map)));
  const known = new Set(on.map((it) => it.map.id));
  const all = [...places];
  const named = new Map<number, MapOf>();
  for (const { map } of all) {
    const own = map === null || known.has(map) ? undefined : maps.get(map);
    if (own) named.set(own.id, own);
  }
  const names = new Set([...on.map((it) => it.map.name), ...[...named.values()].map((it) => it.name)]);
  return {
    kinds,
    on,
    named: [...named.values()].sort((a, b) => a.name.localeCompare(b.name)),
    others: namesOf([...names, ...all.map((it) => it.name)]).filter((it) => !names.has(it)),
  };
}

/** Everybody who drops an item. The kinds with the most foes have the first colors, and bosses are white. */
export function whoDrops(item: Pick<ItemOf, "name">, { foes, places }: Pick<Foes, "foes" | "places">, maps: Maps, mode: Mode): Sought {
  const own = foes.filter((it) => it.drops.some(([name]) => name === item.name));
  const kinds = own
    .map((foe) => ({ foe, spots: spotsIn(foe, mode) }))
    .filter((it) => it.spots.length > 0)
    .sort((a, b) => Number(a.foe.boss) - Number(b.foe.boss) || b.spots.length - a.spots.length || a.foe.name.localeCompare(b.foe.name))
    .map(({ foe, spots }, at): Kind => ({
      key: foe.slug,
      name: foe.name,
      foe: foe.slug,
      color: foe.boss ? BOSS : (COLORS[at] ?? REST),
      isNamed: foe.boss,
      spots: spots.map(([map, , level, x, y]) => ({ map, x, y, words: `level ${level}` })),
    }));
  return withMaps(kinds, maps, own.flatMap((it) => it.places.map((at) => places[at]!)));
}

/** All places of one kind of foe. Those of bosses can also be from a list, which is only about right. */
export function placesOfFoe(foe: Foes["foes"][number], { places }: Pick<Foes, "places">, maps: Maps, mode: Mode): Sought {
  const spots = spotsIn(foe, mode).map(([map, , level, x, y]): Spot => ({ map, x, y, words: `level ${level}` }));
  const seen = new Set(spots.map((it) => it.map));
  const about = foe.about
    .filter((it) => !seen.has(it.map) && (mode === "hard" || !it.hardOnly))
    .map(({ map, x, y, seldom, when }): Spot => ({ map, x, y, words: [...when, ...(seldom ? ["not each time"] : [])].join(", ") || "always there" }));
  const kinds: Kind[] = [
    { key: "seen", name: foe.name, color: FIRST, spots, isNamed: false },
    { key: "about", name: `${foe.name}, about here`, color: GOLD, spots: about },
  ];
  return withMaps(kinds.filter((it) => it.spots.length > 0), maps, foe.places.map((at) => places[at]!));
}

export function placesOfPet(pet: PetOf, { places }: Pick<Pets, "places">, maps: Maps): Sought {
  const usual = Math.min(...pet.places.map(([, level]) => level), ...pet.spots.map(([, level]) => level));
  const at = (isOld: boolean) => pet.spots.filter(([, level]) => level > usual === isOld).map(([map, level, x, y]): Spot => ({ map, x, y, words: `level ${level}` }));
  const kinds: Kind[] = [
    { key: "usual", name: pet.name, color: FIRST, spots: at(false) },
    { key: "older", name: `Older ${pet.name}`, color: GOLD, spots: at(true) },
  ];
  return withMaps(kinds.filter((it) => it.spots.length > 0), maps, pet.places.map(([place]) => places[place]!));
}

export function placesOfNpc(npc: NpcOf, { places }: Pick<Npcs, "places">, maps: Maps): Sought {
  const spots = npc.spots.map(([map, x, y]): Spot => ({ map, x, y, words: "" }));
  return withMaps(spots.length > 0 ? [{ key: npc.slug, name: npc.name, color: ACCENT, spots, isNamed: true }] : [], maps, npc.places.map(([place]) => places[place]!));
}

/** The map or the continent to begin with: what the address asks for, the map of the bar if it is on it, or the one with the most. */
export function firstShown(sought: Sought, asked: string | null, now: string | null, prefersAll: boolean): string | null {
  if (asked !== null) return asked;
  const all = [...sought.on.map((it) => it.map), ...sought.named];
  const [best] = all;
  if (!best) return null;
  if (prefersAll && all.length > 1 && best.continent) return best.continent;
  return (all.find((it) => it.slug === now) ?? best).slug;
}
