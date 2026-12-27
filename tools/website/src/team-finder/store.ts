// What was tried in this browser stays there, so that a night of simulations is not lost with the page.

import type { Basics } from "../build-editor/facts";
import { readTeam } from "../build-editor/team";
import { NOTHING, type Result } from "../measured/results";
import { Shelf } from "../site/kept";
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

interface Place {
  /** Changes when the known teams were measured again: then the simulation is another one. */
  of: string;
  played: Played;
}

/** A place is a map and a mode. */
const PLACES = new Shelf<Place>("team-finder", { most: 200, version: 1 });

export async function readPlayed(place: string, of: string): Promise<Played> {
  const kept = await PLACES.read(place);
  return kept?.of === of ? kept.played : {};
}

export const keepPlayed = (place: string, of: string, played: Played) => PLACES.keep(place, { of, played });

/** What is kept of an entry. */
export const keptOf = ({ own, costs, name, team, changes }: Entry): Kept => (changes.length > 0 ? { own, costs, name, team, changes } : { own, costs });

/** The teams that were made here. */
export const madeHere = (basics: Basics, played: Played): Entry[] =>
  Object.entries(played).flatMap(([key, { own, costs, name, team, changes }]) => {
    const read = team ? readTeam(basics, team) : null;
    return read && changes ? [{ key, name: name ?? read.name, team: read, known: NOTHING, hint: NOTHING, own, costs, changes }] : [];
  });
