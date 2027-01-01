// What to farm for something that Nicholas wants: the item itself, or what a collector wants for it.

import type { FoeOf, NpcOf } from "../site/data";

export interface Farmed {
  item: string;
  /** For one of the wanted ones. */
  each: number;
  /** Who gives the wanted one for it, by the place in the list. Nobody if it is the wanted one itself. */
  npcs: number[];
}

const droppers = (foes: readonly FoeOf[], item: string) => foes.filter((it) => it.drops.some(([name]) => name.toLowerCase() === item.toLowerCase())).length;

/** Collectors give food and drinks for what foes drop, such as a Bowl of Skalefin Soup for 2 Skale Fins. */
export function farmedFor(item: string, foes: readonly FoeOf[], npcs: readonly NpcOf[]): Farmed {
  const offers = npcs.flatMap(({ wares }, npc) =>
    wares.flatMap(({ kind, name, costs }) => (kind === "collector" && name.toLowerCase() === item.toLowerCase() && costs.length === 1 ? [{ npc, item: costs[0]![0], each: costs[0]![1] }] : [])),
  );
  const best = offers.map((it) => ({ ...it, droppers: droppers(foes, it.item) })).sort((a, b) => b.droppers - a.droppers)[0];
  if (!best || best.droppers <= droppers(foes, item)) return { item, each: 1, npcs: [] };
  return { item: best.item, each: best.each, npcs: [...new Set(offers.filter((it) => it.item === best.item).map((it) => it.npc))] };
}
