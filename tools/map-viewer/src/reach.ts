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

/**
 * All pieces outside the largest part that is connected without going through an exit. This is a guess at what cannot be
 * reached, for maps where nobody is known.
 */
export function outsideLargest(
  pieces: ReadonlyMap<number, Piece>,
  links: Iterable<readonly [number, number]>,
  exits: readonly Spot[],
): Set<number> {
  const beside = ways(pieces, links, exits);
  const seen = new Set<number>();
  let [largest, most] = [new Set<number>(), 0];
  for (const start of pieces.keys()) {
    if (seen.has(start)) continue;
    const part = new Set([start]);
    let size = 0;
    for (const place of part) {
      seen.add(place);
      const p = pieces.get(place);
      if (p) size += ((p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft)) / 2;
      for (const other of beside.get(place) ?? []) part.add(other);
    }
    if (size > most) [largest, most] = [part, size];
  }
  return new Set([...pieces.keys()].filter((place) => !largest.has(place)));
}

/** From each piece to those one can walk to, without the ways through an exit. */
function ways(pieces: ReadonlyMap<number, Piece>, links: Iterable<readonly [number, number]>, exits: readonly Spot[]): Map<number, number[]> {
  const middles = new Map([...pieces].map(([place, p]) => [place, middle(p)]));
  const beside = new Map<number, number[]>();
  const add = (one: number, other: number) => {
    const known = beside.get(one);
    if (known) known.push(other);
    else beside.set(one, [other]);
  };
  for (const [one, other] of links) {
    const [a, b] = [middles.get(one), middles.get(other)];
    if (!a || !b || exits.some((exit) => away(exit, a, b) < EXIT)) continue;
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
