// What was tried in this browser stays there, so that a night of simulations is not lost with the page.

import type { Basics } from "../build-editor/facts";
import { readTeam } from "../build-editor/team";
import { NOTHING, type Result } from "../measured/results";
import { keep, readKept } from "../site/now";
import type { Entry } from "./search";

/** The own runs of an entry, and the whole team only of those that were made here. */
interface Kept {
  own: Result;
  costs: number[];
  name?: string;
  team?: unknown;
  changes?: string[];
}
export type Played = Record<string, Kept>;

/** More places than this would fill what a page may keep. */
const MOST_PLACES = 12;
const KEY = "team-finder";

interface Place {
  /** Changes when the known teams were measured again: then the simulation is another one. */
  of: string;
  played: Played;
}

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const readAll = (): Record<string, Place> => {
  const kept = readKept(KEY);
  return isObject(kept) ? (kept as Record<string, Place>) : {};
};

export function readPlayed(place: string, of: string): Played {
  const kept = readAll()[place];
  return isObject(kept) && kept.of === of && isObject(kept.played) ? kept.played : {};
}

/** What is kept of an entry. */
export const keptOf = ({ own, costs, name, team, changes }: Entry): Kept => (changes.length > 0 ? { own, costs, name, team, changes } : { own, costs });

export function keepPlayed(place: string, of: string, played: Played) {
  const { [place]: _, ...others } = readAll();
  keep(KEY, Object.fromEntries([[place, { of, played }], ...Object.entries(others)].slice(0, MOST_PLACES)));
}

/** The teams that were made here. */
export const madeHere = (basics: Basics, played: Played): Entry[] =>
  Object.entries(played).flatMap(([key, { own, costs, name, team, changes }]) => {
    const read = team ? readTeam(basics, team) : null;
    return read && changes ? [{ key, name: name ?? read.name, team: read, known: NOTHING, hint: NOTHING, own, costs, changes }] : [];
  });
