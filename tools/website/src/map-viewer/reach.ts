// Which ground one can get to. A map can hold ground behind its exits that belongs to its neighbours.

import type { Piece } from "./ground";
import { EXIT, distance, neighbours, size, type Ground } from "./portal";

export interface Spot {
  x: number;
  y: number;
  /** Level of the ground, if it is known */
  plane?: number;
}

/** A place can stand this far beside the ground, such as a trader behind a table. */
const BESIDE = 300;

/**
 * The pieces that cannot be reached from any of the places without going through an exit.
 * None if no place is known, because then nothing says on which side of the exits the map is.
 */
export function unreachable({ pieces, links }: Ground, exits: readonly Spot[], from: readonly Spot[]): Set<number> {
  const beside = neighbours(links);
  const reached = new Set<number>();
  // Who stands in an exit may stand on either side of it
  for (const at of from.filter((at) => exits.every((exit) => Math.hypot(exit.x - at.x, exit.y - at.y) >= EXIT))) {
    const best = placeOf(pieces, at);
    if (best !== undefined) reached.add(best);
  }
  if (reached.size === 0) return new Set();
  // A set also goes through what is added on the way
  for (const place of reached) for (const other of beside.get(place) ?? []) reached.add(other);
  return new Set([...pieces.keys()].filter((place) => !reached.has(place)));
}

/** Ground that is connected without going through an exit. */
export interface Part {
  places: Set<number>;
  size: number;
  /** The exits at its edge */
  exits: Set<number>;
}

/** The parts of the ground, the largest one first. */
export function partsOf({ pieces, links, gates }: Ground): Part[] {
  const beside = neighbours(links);
  const cut = new Map<number, Set<number>>();
  for (const { exit, one, other } of gates) {
    for (const place of [one, other]) {
      const known = cut.get(place);
      if (known) known.add(exit);
      else cut.set(place, new Set([exit]));
    }
  }
  const seen = new Set<number>();
  const parts: Part[] = [];
  for (const start of pieces.keys()) {
    if (seen.has(start)) continue;
    const part: Part = { places: new Set([start]), size: 0, exits: new Set() };
    // A set also goes through what is added on the way
    for (const place of part.places) {
      seen.add(place);
      const p = pieces.get(place);
      if (p) part.size += size(p);
      for (const exit of cut.get(place) ?? []) part.exits.add(exit);
      for (const other of beside.get(place) ?? []) part.places.add(other);
    }
    parts.push(part);
  }
  return parts.sort((a, b) => b.size - a.size);
}

/** A map, and where its exits are known to be. The ground can hold exits of its neighbours too. */
export interface Owner {
  id: number;
  portals: readonly Spot[];
  /** Places that are known to be on it, such as those of bosses */
  known: readonly Spot[];
  kind: Kind;
}

/** A mission has the same number as its outpost, but not the same ground. */
export type Kind = "land" | "town" | "mission";

/** `name` as the program has it, and what areas with this name are for the wiki. */
export function kindOf(name: string, areas: ReadonlySet<string>): Kind {
  if (name.endsWith(" Explorable")) return "land";
  if (name.endsWith(" Mission") || areas.has("Mission")) return "mission";
  return areas.has("Explorable area") ? "land" : "town";
}

/** A known exit and one of the ground are the same if they are not further apart. */
const SAME_EXIT = 300;
/** Smaller parts, compared to all of the ground, are only crumbs at the exits. */
export const CRUMB = 0.003;

/**
 * The pieces that cannot be reached, for each of the maps that share the ground, without knowing where NPCs are. The part with
 * most of the known places belongs to a map, or else the one at the most of its exits. If that does not tell, only what lies
 * behind an exit is taken for unreachable.
 */
export function beyondOf(maps: readonly Owner[], ground: Ground, exits: readonly Spot[]): Map<number, Set<number>> {
  const parts = partsOf(ground);
  const all = parts.reduce((sum, part) => sum + part.size, 0);
  const large = parts.filter((part) => part.size > all * CRUMB);
  const candidates = maps.map((map) => {
    const own = map.portals.map((portal) => nearest(exits, portal)).filter((exit) => exit !== undefined);
    const counts = new Map(large.map((part) => [part, own.filter((exit) => part.exits.has(exit)).length]));
    const most = Math.max(0, ...counts.values());
    const sure = holding(large, ground.pieces, map.known);
    return { map, own, sure, best: sure ? [sure] : most > 0 ? large.filter((part) => counts.get(part) === most) : [] };
  });
  // The land is the largest part at its exits, so it can choose first. Then come those that are sure
  const order = ({ map, sure, best }: (typeof candidates)[number]) => (sure || map.kind === "land" ? 0 : best.length === 1 ? 1 : 2);
  candidates.sort((a, b) => order(a) - order(b) || b.own.length - a.own.length);
  const taken = new Set<Part>();
  const found = new Map<number, Set<number>>();
  for (const { map, best } of candidates) {
    const free = best.filter((part) => !taken.has(part));
    let home = free.length > 0 ? free : best;
    const largest = large[0];
    // An exit alone does not tell its two sides apart
    if (map.kind === "land") home = home.slice(0, 1);
    const isSure = home.length === 1 && map.kind !== "mission";
    if (isSure) taken.add(home[0]!);
    else if (largest && !home.includes(largest) && (map.kind === "mission" || !taken.has(largest))) home = [...home, largest];
    // A quest can have an area for itself, under another number. Nothing says where it is, so it is the same as the area
    if (home.length === 0 && largest) home = [largest];
    const beyond = parts.filter((part) => !home.includes(part) && (isSure || part.exits.size > 0));
    found.set(map.id, new Set(beyond.flatMap((part) => [...part.places])));
  }
  return found;
}

/** The part that more than half of the places are on. */
function holding(parts: readonly Part[], pieces: ReadonlyMap<number, Piece>, known: readonly Spot[]): Part | undefined {
  const counts = new Map<Part, number>();
  for (const at of known) {
    const place = placeOf(pieces, at);
    const part = parts.find(({ places }) => place !== undefined && places.has(place));
    if (part) counts.set(part, (counts.get(part) ?? 0) + 1);
  }
  return [...counts].find(([, count]) => count * 2 > known.length)?.[0];
}

/** The piece somebody stands on, or a little beside. */
function placeOf(pieces: ReadonlyMap<number, Piece>, at: Spot): number | undefined {
  let [best, least] = [undefined as number | undefined, BESIDE];
  for (const [place, piece] of pieces) {
    // On a bridge and not under it, if it stands there
    const far = distance(piece, at) + (at.plane === undefined || piece.plane === at.plane ? 0 : 1);
    if (far <= least) [best, least] = [place, far];
  }
  return best;
}

export function nearest(exits: readonly Spot[], portal: Spot): number | undefined {
  let [best, least] = [undefined as number | undefined, SAME_EXIT];
  for (const [number, exit] of exits.entries()) {
    const far = Math.hypot(exit.x - portal.x, exit.y - portal.y);
    if (far <= least) [best, least] = [number, far];
  }
  return best;
}

/** Whether a place is on one of the pieces, or as near as an exit is to the ground it leads from. */
export const isNear = (pieces: Iterable<Piece>, at: Spot, within = EXIT) => [...pieces].some((piece) => distance(piece, at) < within);
