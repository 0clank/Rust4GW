// What somebody has and has done in the game: lists of slugs. Whatever is ticked on one page counts on all others, and who is signed in has it
// on all devices. The heroes are not here, but in team-finder/have.ts, as those that one does not have.

import { useEffect, useState } from "react";
import { hearArrived, hearKept, keep, readKept } from "./kept";

/** Where each list is. A new one only needs a line here: account/shelves.ts takes all of them into the account. */
export const LISTS = {
  elites: "site.elites",
  /** Skills that are not elite. */
  skills: "site.skills",
  /** Runes and insignias, each in the armor of somebody, and the second one of the same with a number: `gwen.rune-of-vitae` and `gwen.rune-of-vitae.2`. */
  runes: "site.runes",
  /** Maps that were vanquished, by the names in today/rotation.ts. */
  vanquished: "site.vanquished",
  /** Missions that count for the titles of each mode: with their bonus, or with the reward of a master. */
  missions: "site.missions",
  hardMissions: "site.missions.hard",
  /** Steps of the path for beginners, by their slugs in beginner/steps.ts. */
  steps: "site.steps",
} as const;
export type List = keyof typeof LISTS;

export function readOwned(list: List): Set<string> {
  const kept = readKept(LISTS[list]);
  return new Set(Array.isArray(kept) ? kept.map(String) : []);
}

/** Ticks one or several, or takes the tick away. What another tab has ticked in the meantime stays. */
export function tick(list: List, slugs: string | readonly string[], isOwned: boolean) {
  const all = readOwned(list);
  for (const slug of typeof slugs === "string" ? [slugs] : slugs) {
    if (isOwned) all.add(slug);
    else all.delete(slug);
  }
  keep(LISTS[list], [...all]);
}

/** Does something each time when a list has changed: on this page, in another tab, or on another device of the account. The result ends it. */
export function hearOwned(list: List, hear: () => void): () => void {
  const key = LISTS[list];
  const ifThis = (it: string) => void (it === key && hear());
  const ends = [hearKept(ifThis), hearArrived(ifThis)];
  const inTab = (event: StorageEvent) => event.key === key && hear();
  addEventListener("storage", inTab);
  return () => {
    for (const end of ends) end();
    removeEventListener("storage", inTab);
  };
}

/** A list, and what ticks something in it. */
export function useOwned(list: List): [owned: ReadonlySet<string>, tick: (slugs: string | readonly string[], isOwned: boolean) => void] {
  const [owned, setOwned] = useState<ReadonlySet<string>>(() => readOwned(list));
  useEffect(() => hearOwned(list, () => setOwned(readOwned(list))), [list]);
  return [owned, (slugs, isOwned) => tick(list, slugs, isOwned)];
}
