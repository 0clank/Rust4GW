// Which ground one can get to. A map can hold ground behind its exits that belongs to its neighbours.

import type { Piece } from "./ground";

interface Spot {
  x: number;
  y: number;
  /** Level of the ground, if it is known */
  plane?: number;
}

/** An exit closes the way this far around it. From 200 to 900 the recorded maps come out the same, so its real width is not needed. */
const EXIT = 400;
/** A place can stand this far beside the ground, such as a trader behind a table. */
const BESIDE = 300;

/**
 * The pieces that cannot be reached from any of the places without going through an exit.
 * None if no place is known, because then nothing says on which side of the exits the map is.
 */
export function unreachable(
  pieces: ReadonlyMap<number, Piece>,
  links: Iterable<readonly [number, number]>,
  exits: readonly Spot[],
  from: readonly Spot[],
): Set<number> {
  const beside = ways(pieces, links, exits);
  const reached = new Set<number>();
  // Who stands in an exit may stand on either side of it
  for (const at of from.filter((at) => exits.every((exit) => Math.hypot(exit.x - at.x, exit.y - at.y) >= EXIT))) {
    let [best, least] = [undefined as number | undefined, BESIDE];
    for (const [place, piece] of pieces) {
      // On a bridge and not under it, if it stands there
      const far = beyond(piece, at) + (piece.plane === at.plane ? 0 : 1);
      if (far <= least) [best, least] = [place, far];
    }
    if (best !== undefined) reached.add(best);
  }
  if (reached.size === 0) return new Set();
  // A set also goes through what is added on the way
  for (const place of reached) for (const other of beside.get(place) ?? []) reached.add(other);
  return new Set([...pieces.keys()].filter((place) => !reached.has(place)));
}

/** Ground that is connected without going through an exit. */
interface Part {
  places: Set<number>;
  size: number;
  /** The exits at its edge */
  exits: Set<number>;
}

/** The parts of the ground, the largest one first. */
function partsOf(pieces: ReadonlyMap<number, Piece>, links: Iterable<readonly [number, number]>, exits: readonly Spot[]): Part[] {
  const cut = new Map<number, Set<number>>();
  const beside = ways(pieces, links, exits, (exit, place) => {
    const known = cut.get(place);
    if (known) known.add(exit);
    else cut.set(place, new Set([exit]));
  });
  const seen = new Set<number>();
  const parts: Part[] = [];
  for (const start of pieces.keys()) {
    if (seen.has(start)) continue;
    const part: Part = { places: new Set([start]), size: 0, exits: new Set() };
    // A set also goes through what is added on the way
    for (const place of part.places) {
      seen.add(place);
      const p = pieces.get(place);
      if (p) part.size += ((p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft)) / 2;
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
const CRUMB = 0.003;

/**
 * The pieces that cannot be reached, for each of the maps that share the ground, without knowing anybody there. The part that
 * lies at the most exits of a map belongs to it. If that does not tell, only what lies behind an exit is taken for unreachable.
 */
export function beyondOf(
  maps: readonly Owner[],
  pieces: ReadonlyMap<number, Piece>,
  links: Iterable<readonly [number, number]>,
  exits: readonly Spot[],
): Map<number, Set<number>> {
  const parts = partsOf(pieces, links, exits);
  const all = parts.reduce((sum, part) => sum + part.size, 0);
  const large = parts.filter((part) => part.size > all * CRUMB);
  const candidates = maps.map((map) => {
    const own = map.portals.map((portal) => nearest(exits, portal)).filter((exit) => exit !== undefined);
    const counts = new Map(large.map((part) => [part, own.filter((exit) => part.exits.has(exit)).length]));
    const most = Math.max(0, ...counts.values());
    return { map, own, best: most > 0 ? large.filter((part) => counts.get(part) === most) : [] };
  });
  // The land is the largest part at its exits, so it can choose first. Then come those that are sure
  const order = ({ map, best }: (typeof candidates)[number]) => (map.kind === "land" ? 0 : best.length === 1 ? 1 : 2);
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
    const beyond = parts.filter((part) => !home.includes(part) && (isSure || part.exits.size > 0));
    found.set(map.id, new Set(beyond.flatMap((part) => [...part.places])));
  }
  return found;
}

function nearest(exits: readonly Spot[], portal: Spot): number | undefined {
  let [best, least] = [undefined as number | undefined, SAME_EXIT];
  for (const [number, exit] of exits.entries()) {
    const far = Math.hypot(exit.x - portal.x, exit.y - portal.y);
    if (far <= least) [best, least] = [number, far];
  }
  return best;
}

/** From each piece to those one can walk to, without the ways through an exit. `cut` hears of the pieces on both sides of these. */
function ways(
  pieces: ReadonlyMap<number, Piece>,
  links: Iterable<readonly [number, number]>,
  exits: readonly Spot[],
  cut?: (exit: number, place: number) => void,
): Map<number, number[]> {
  const middles = new Map([...pieces].map(([place, p]) => [place, middle(p)]));
  const beside = new Map<number, number[]>();
  const add = (one: number, other: number) => {
    const known = beside.get(one);
    if (known) known.push(other);
    else beside.set(one, [other]);
  };
  for (const [one, other] of links) {
    const [a, b] = [middles.get(one), middles.get(other)];
    if (!a || !b) continue;
    let isOpen = true;
    for (const [number, exit] of exits.entries()) {
      if (away(exit, a, b) >= EXIT) continue;
      isOpen = false;
      cut?.(number, one);
      cut?.(number, other);
    }
    if (!isOpen) continue;
    add(one, other);
    add(other, one);
  }
  return beside;
}

/** Whether a place is on one of the pieces, or as near as an exit is to the ground it leads from. */
export const isNear = (pieces: Iterable<Piece>, at: Spot) => [...pieces].some((piece) => beyond(piece, at) < EXIT);

const middle = (p: Piece): Spot => ({ x: (p.topLeft + p.topRight + p.bottomLeft + p.bottomRight) / 4, y: (p.top + p.bottom) / 2 });

/** How far a point is from the line between two others. */
function away(from: Spot, a: Spot, b: Spot): number {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const along = length > 0 ? Math.min(1, Math.max(0, ((from.x - a.x) * dx + (from.y - a.y) * dy) / length)) : 0;
  return Math.hypot(a.x + dx * along - from.x, a.y + dy * along - from.y);
}

/** How far a point is beside a piece, 0 on it. */
function beyond(p: Piece, at: Spot): number {
  const y = Math.min(p.top, Math.max(p.bottom, at.y));
  const down = p.top > p.bottom ? (p.top - y) / (p.top - p.bottom) : 0;
  const left = p.topLeft + (p.bottomLeft - p.topLeft) * down;
  const right = p.topRight + (p.bottomRight - p.topRight) * down;
  return Math.hypot(Math.min(right, Math.max(left, at.x)) - at.x, y - at.y);
}
