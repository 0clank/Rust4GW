// What was tried in this browser stays there, so that a night of simulations is not lost with the page.

import type { Basics } from "../build-editor/facts";
import { readTeam } from "../build-editor/team";
import { NOTHING, type Result } from "../measured/results";
import type { MeasuredPlace } from "../measured/measured";
import { Shelf } from "../site/kept";
import { hashOf } from "./hash";
import type { Entry } from "./search";

/** The own runs of an entry, and the whole team only of those that were made here. */
interface Kept {
  own: Result;
  /** The seed of the first of them, if it is not the usual one. */
  first?: number;
  costs: number[];
  name?: string;
  team?: unknown;
  changes?: string[];
}
export type Played = Record<string, Kept>;

interface Place {
  /** Changes when the known teams were measured again: then the simulation is another one. */
  of: string;
  played: Played;
}

/** What was measured in a place, as `of` has it. */
export const signOf = (measured: MeasuredPlace | null) => hashOf(JSON.stringify(measured?.teams ?? []));

/** A place is a map and a mode. */
const PLACES = new Shelf<Place>("team-finder", { most: 200, version: 1 });

export async function readPlayed(place: string, of: string): Promise<Played> {
  const kept = await PLACES.read(place);
  return kept?.of === of ? kept.played : {};
}

export const keepPlayed = (place: string, of: string, played: Played) => PLACES.keep(place, { of, played });

/** What is kept of an entry. */
export function keptOf({ own, first, costs, name, team, changes }: Entry): Kept {
  const runs = { own, costs, ...(first === undefined ? {} : { first }) };
  return changes.length > 0 ? { ...runs, name, team, changes } : runs;
}

/** The teams that were made here. */
export const madeHere = (basics: Basics, played: Played): Entry[] =>
  Object.entries(played).flatMap(([key, { own, costs, name, team, changes }]) => {
    const read = team ? readTeam(basics, team) : null;
    return read && changes ? [{ key, name: name ?? read.name, team: read, known: NOTHING, hint: NOTHING, own, costs, changes }] : [];
  });
