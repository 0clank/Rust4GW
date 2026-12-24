// Splits the ground at the exits, so that it ends at the portal and not at the next side of a piece.

import { shared, sides, type Piece } from "./ground";
import type { Heights } from "./relief";

interface Spot {
  x: number;
  y: number;
}

type Link = [number, number];

/** Two pieces that touch at an exit. One can only get from one to the other through it. */
export interface Gate {
  exit: number;
  one: number;
  other: number;
}

export interface Ground {
  pieces: Map<number, Piece>;
  /** Without the gates */
  links: Link[];
  gates: Gate[];
  /** For each new piece the one it was a part of */
  from: Map<number, number>;
}

/** The links together with the gates, for drawing: an open portal is no wall. */
export const allLinks = ({ links, gates }: Ground): Link[] => [...links, ...gates.map(({ one, other }): Link => [one, other])];

/** The ground can begin this far beside an exit. */
export const EXIT = 400;
/** No portal is wider than twice this. */
const WIDEST = 1500;
const NEARBY = 3000;
/** Lines up to this many times longer than the shortest one are tried. */
const LONGER = 3;
const STEP = 10;
const ASIDE = 25;
/** So far a cut goes into the wall, because corners are rounded. */
const INTO_WALL = 25;
/** Directions that are tried for the line of a portal. None is flat, because pieces are split from top to bottom. */
const DIRECTIONS = Array.from({ length: 36 }, (_, i) => ((i * 5 + 2.5) * Math.PI) / 180);
/** What is smaller, in square units, is no land behind an exit. */
const LAND = 1e6;
const ROUNDING = 0.01;
/** Pieces that touch on less than this only do so because of rounding. */
const TOUCH = 2;

/**
 * Each exit is closed by the shortest line through it that keeps its two sides apart. If none is found though it has two sides,
 * all links around the exit are closed, whose pieces can reach a little over the portal.
 */
export function splitAt(pieces: ReadonlyMap<number, Piece>, links: Iterable<readonly [number, number]>, exits: readonly Spot[]): Ground {
  let ground: Ground = { pieces: new Map(pieces), links: Array.from(links, ([a, b]): Link => [a, b]), gates: [], from: new Map() };
  for (const [exit, at] of exits.entries()) {
    const middle = onGround(ground.pieces, at);
    if (!middle) continue;
    // The way back through an exit that comes later does not count
    const later = exits.slice(exit + 1).reduce((all, other) => around(all, -1, other), nearby(ground, at));
    const { line, isClosed } = lineAt(later, exit, middle);
    // Where one can walk around the exit, or nothing lies behind it, closing all around it would only cut off crumbs
    const isLine = line && (isClosed || !hasBothSides(around(later, exit, at), exit));
    ground = isLine ? splitBy(ground, exit, ...line) : around(ground, exit, at);
  }
  return ground;
}

/** Only what is near an exit, to try lines quickly. A way around it that is longer does no harm. */
function nearby({ pieces, links, gates, from }: Ground, at: Spot): Ground {
  const near = new Map([...pieces].filter(([, piece]) => distance(piece, at) < NEARBY));
  return {
    pieces: near,
    links: links.filter(([one, other]) => near.has(one) && near.has(other)),
    gates: gates.filter(({ one, other }) => near.has(one) && near.has(other)),
    from,
  };
}

function lineAt(ground: Ground, exit: number, at: Spot): { line?: [Spot, Spot]; isClosed: boolean } {
  const close = [...ground.pieces.values()].filter((p) => distance(p, at) < WIDEST + ASIDE);
  const free = (from: Spot, angle: number) => {
    let far = 0;
    const on = () => close.some((p) => distance(p, { x: from.x + Math.cos(angle) * far, y: from.y + Math.sin(angle) * far }) < 1);
    while (far < WIDEST && on()) far += STEP;
    return far;
  };
  const linesFrom = (from: Spot) => {
    const all = DIRECTIONS.map((angle) => ({ from, angle, there: free(from, angle), back: free(from, angle + Math.PI) }))
      .filter(({ there, back }) => there > 0 && back > 0)
      .sort((a, b) => a.there + a.back - b.there - b.back);
    // A line along the way would cut off one side of it
    return all.filter(({ there, back }) => there + back <= LONGER * (all[0]!.there + all[0]!.back));
  };
  const longer = ({ from, angle, there, back }: ReturnType<typeof linesFrom>[number], least: number): [Spot, Spot] => {
    const end = (far: number): Spot => ({ x: from.x + Math.cos(angle) * far, y: from.y + Math.sin(angle) * far });
    return [end(Math.max(there, least) + INTO_WALL), end(-Math.max(back, least) - INTO_WALL)];
  };
  const lines = linesFrom(at);
  // A line can run along the side of a piece, where rounding decides what touches. A little beside it is as good
  const beside = lines.slice(0, 6).flatMap(({ angle }) =>
    [ASIDE, -ASIDE].map((far): Spot => ({ x: at.x - Math.sin(angle) * far, y: at.y + Math.cos(angle) * far })),
  );
  // A post beside the portal ends a line too early, so longer ones are tried after that
  const tries: [() => typeof lines, number][] = [
    [() => lines, 0],
    ...beside.map((from): [() => typeof lines, number] => [() => linesFrom(from).slice(0, 6), 0]),
    [() => lines, EXIT],
  ];
  for (const [some, least] of tries) {
    for (const next of some()) {
      const line = longer(next, least);
      if (keepsApart(splitBy(ground, exit, ...line), exit, at)) return { line, isClosed: true };
    }
  }
  return { line: lines[0] && longer(lines[0], 0), isClosed: false };
}

/** Closes all links that come near the exit. */
function around(ground: Ground, exit: number, at: Spot): Ground {
  const centers = new Map([...ground.pieces].map(([place, p]) => [place, center(p)]));
  const gates = [...ground.gates];
  const links = ground.links.filter(([one, other]) => {
    const [a, b] = [centers.get(one), centers.get(other)];
    if (!a || !b || away(at, a, b) >= EXIT) return true;
    gates.push({ exit, one, other });
    return false;
  });
  return { ...ground, links, gates };
}

/** Whether an exit that is closed parts two pieces of land, and not only crumbs from one. */
function hasBothSides({ pieces, links, gates }: Ground, exit: number): boolean {
  const beside = neighbours(links);
  const seen = new Set<number>();
  let sides = 0;
  for (const start of gates.filter((gate) => gate.exit === exit).flatMap(({ one, other }) => [one, other])) {
    if (seen.has(start)) continue;
    const part = new Set([start]);
    // A set also goes through what is added on the way
    for (const place of part) for (const other of beside.get(place) ?? []) part.add(other);
    for (const place of part) seen.add(place);
    if ([...part].reduce((sum, place) => sum + size(pieces.get(place)!), 0) > LAND) sides++;
  }
  return sides > 1;
}

/** Whether one cannot walk from one side of the exit to the other. */
function keepsApart({ pieces, links, gates }: Ground, exit: number, at: Spot): boolean {
  const own = gates.filter((gate) => gate.exit === exit);
  const far = ({ one, other }: Gate) => distance(pieces.get(one)!, at) + distance(pieces.get(other)!, at);
  const gate = own.reduce<Gate | undefined>((best, next) => (best && far(best) <= far(next) ? best : next), undefined);
  if (!gate) return false;
  const beside = neighbours(links);
  const reached = new Set([gate.one]);
  // A set also goes through what is added on the way
  for (const place of reached) {
    if (place === gate.other) return false;
    for (const other of beside.get(place) ?? []) reached.add(other);
  }
  return true;
}

export function neighbours(links: Iterable<readonly [number, number]>): Map<number, number[]> {
  const beside = new Map<number, number[]>();
  const add = (one: number, other: number) => {
    const known = beside.get(one);
    if (known) known.push(other);
    else beside.set(one, [other]);
  };
  for (const [one, other] of links) {
    add(one, other);
    add(other, one);
  }
  return beside;
}

/** Splits all pieces on the line from `a` to `b`, which must not be flat. */
function splitBy(ground: Ground, exit: number, a: Spot, b: Spot): Ground {
  const pieces = new Map(ground.pieces);
  const from = new Map(ground.from);
  const parts = new Map<number, number[]>();
  /** Of those at the line. The two sides never touch, but on very thin pieces it can look like it */
  const sideOf = new Map<number, number>();
  const links: Link[] = [];
  const gates: Gate[] = [];
  let next = Math.max(...pieces.keys()) + 1;
  for (const [place, piece] of ground.pieces) {
    const on = within(piece, a, b);
    if (!on) continue;
    const { upper, left, right, lower } = splitPiece(piece, ...on);
    pieces.delete(place);
    const add = (part: Piece | undefined) => {
      if (!part) return undefined;
      pieces.set(next, part);
      from.set(next, ground.from.get(place) ?? place);
      return next++;
    };
    const [above, west, east, below] = [add(upper), add(left), add(right), add(lower)];
    from.delete(place);
    if (west !== undefined) sideOf.set(west, -1);
    if (east !== undefined) sideOf.set(east, 1);
    parts.set(place, [above, west, east, below].filter((part) => part !== undefined));
    for (const band of [above, below]) {
      for (const side of [west, east]) {
        if (band !== undefined && side !== undefined && touch(pieces.get(band)!, pieces.get(side)!)) links.push([band, side]);
      }
    }
    if (west !== undefined && east !== undefined) gates.push({ exit, one: west, other: east });
  }
  const pairs = (one: number, other: number): Link[] => {
    const [ones, others] = [parts.get(one), parts.get(other)];
    if (!ones && !others) return [[one, other]];
    const all = (ones ?? [one]).flatMap((x) => (others ?? [other]).map((y): Link => [x, y]));
    return all.filter(([x, y]) => (sideOf.get(x) ?? 0) * (sideOf.get(y) ?? 0) >= 0 && touch(pieces.get(x)!, pieces.get(y)!));
  };
  for (const [one, other] of ground.links) links.push(...pairs(one, other));
  for (const gate of ground.gates) gates.push(...pairs(gate.one, gate.other).map(([one, other]) => ({ exit: gate.exit, one, other })));
  return { pieces, links, gates, from };
}

/** The part of the line that is on the piece, its upper end first. */
function within(p: Piece, a: Spot, b: Spot): [Spot, Spot] | undefined {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const height = p.top - p.bottom;
  // Some pieces are only a line that links others
  if (height <= 0) {
    const t = (p.top - a.y) / dy;
    const x = a.x + dx * t;
    const isOn = t >= 0 && t <= 1 && x > Math.min(p.topLeft, p.bottomLeft) && x < Math.max(p.topRight, p.bottomRight);
    return isOn ? [{ x, y: p.top }, { x, y: p.top }] : undefined;
  }
  let [from, to] = [0, 1];
  // Keeps what is on the inner side, where `start + along * t` is not below 0
  const keep = (start: number, along: number) => {
    if (along > 0) from = Math.max(from, -start / along);
    else if (along < 0) to = Math.min(to, -start / along);
    else if (start < 0) to = -1;
  };
  keep(p.top - a.y, -dy);
  keep(a.y - p.bottom, dy);
  const left = (p.topLeft - p.bottomLeft) / height;
  const right = (p.topRight - p.bottomRight) / height;
  keep(a.x - p.bottomLeft - left * (a.y - p.bottom), dx - left * dy);
  keep(p.bottomRight + right * (a.y - p.bottom) - a.x, right * dy - dx);
  if ((to - from) * Math.hypot(dx, dy) < 1) return undefined;
  const at = (t: number): Spot => ({ x: a.x + dx * t, y: a.y + dy * t });
  const [upper, lower] = dy < 0 ? [at(from), at(to)] : [at(to), at(from)];
  // Not a little beside the corner because of rounding, where a strip without height would lead around the line
  if (p.top - upper.y < ROUNDING) upper.y = p.top;
  if (lower.y - p.bottom < ROUNDING) lower.y = p.bottom;
  return [upper, lower];
}

/** What is above the line, on its two sides and below it. Each of them has a flat upper and lower side again. */
function splitPiece(p: Piece, a: Spot, b: Spot) {
  const down = (y: number) => (p.top > p.bottom ? (p.top - y) / (p.top - p.bottom) : 0);
  const left = (y: number) => grid(p, down(y), 0)[0];
  const right = (y: number) => grid(p, down(y), 1)[0];
  const band = (top: number, bottom: number): Piece => ({
    plane: p.plane, top, topLeft: left(top), topRight: right(top), bottom, bottomLeft: left(bottom), bottomRight: right(bottom),
  });
  const middle = band(a.y, b.y);
  return {
    upper: p.top > a.y ? band(p.top, a.y) : undefined,
    left: { ...middle, topRight: a.x, bottomRight: b.x },
    right: { ...middle, topLeft: a.x, bottomLeft: b.x },
    lower: b.y > p.bottom ? band(b.y, p.bottom) : undefined,
  };
}

/** Whether they share a part of a side. */
function touch(one: Piece, other: Piece): boolean {
  // Upper and lower sides come first, and are flat. A flat side never lies on one that is not
  return sides(one).some((a, i) =>
    sides(other).some((b, j) => {
      if (i < 2 !== j < 2) return false;
      const part = shared(a, b);
      return part !== undefined && (part[1] - part[0]) * Math.hypot(a.x2 - a.x1, a.y2 - a.y1) > TOUCH;
    }),
  );
}

/** The heights of pieces that were split, taken from those of the whole ones. */
export function splitHeights(heights: ReadonlyMap<number, Heights>, before: ReadonlyMap<number, Piece>, { pieces, from }: Ground): Map<number, Heights> {
  const found = new Map([...heights].filter(([place]) => pieces.has(place)));
  for (const [place, old] of from) {
    const [part, whole, known] = [pieces.get(place), before.get(old), heights.get(old)];
    if (!part || !whole || !known) continue;
    const { columns, all } = known;
    const rows = all.length / columns;
    if (columns < 2 || rows < 2 || !Number.isInteger(rows)) continue;
    found.set(place, {
      columns,
      all: all.map((_, i) => {
        const [x, y] = grid(part, Math.floor(i / columns) / (rows - 1), (i % columns) / (columns - 1));
        const down = (whole.top - y) / (whole.top - whole.bottom);
        const [start] = grid(whole, down, 0);
        const [end] = grid(whole, down, 1);
        const along = end > start ? (x - start) / (end - start) : 0;
        return between(all, rows, columns, down * (rows - 1), along * (columns - 1));
      }),
    });
  }
  return found;
}

/** A point of a piece, `down` and `along` from 0 to 1. */
function grid(p: Piece, down: number, along: number): [number, number] {
  const left = p.topLeft + (p.bottomLeft - p.topLeft) * down;
  const right = p.topRight + (p.bottomRight - p.topRight) * down;
  return [left + (right - left) * along, p.top + (p.bottom - p.top) * down];
}

/** The height between four known ones. Those that are missing do not count. */
function between(all: (number | null)[], rows: number, columns: number, row: number, column: number): number | null {
  const [i, j] = [Math.min(rows - 2, Math.max(0, Math.floor(row))), Math.min(columns - 2, Math.max(0, Math.floor(column)))];
  const [down, right] = [Math.min(1, Math.max(0, row - i)), Math.min(1, Math.max(0, column - j))];
  let [sum, weights] = [0, 0];
  for (const [di, dj, weight] of [[0, 0, (1 - down) * (1 - right)], [0, 1, (1 - down) * right], [1, 0, down * (1 - right)], [1, 1, down * right]] as const) {
    const height = all[(i + di) * columns + j + dj];
    if (height === null || height === undefined) continue;
    sum += height * weight;
    weights += weight;
  }
  return weights > 0 ? sum / weights : null;
}

/** The place itself, or the nearest one on the ground. */
function onGround(pieces: ReadonlyMap<number, Piece>, at: Spot): Spot | undefined {
  let [best, least] = [undefined as Spot | undefined, EXIT];
  for (const piece of pieces.values()) {
    const spot = nearestOn(piece, at);
    const far = Math.hypot(spot.x - at.x, spot.y - at.y);
    if (far < least) [best, least] = [spot, far];
  }
  return best;
}

export const size = (p: Piece) => ((p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft)) / 2;

const center = (p: Piece): Spot => ({ x: (p.topLeft + p.topRight + p.bottomLeft + p.bottomRight) / 4, y: (p.top + p.bottom) / 2 });

function nearestOn(p: Piece, at: Spot): Spot {
  const y = Math.min(p.top, Math.max(p.bottom, at.y));
  const down = p.top > p.bottom ? (p.top - y) / (p.top - p.bottom) : 0;
  const [[left], [right]] = [grid(p, down, 0), grid(p, down, 1)];
  return { x: Math.min(right, Math.max(left, at.x)), y };
}

/** How far a point is beside a piece, 0 on it. */
export function distance(p: Piece, at: Spot): number {
  const spot = nearestOn(p, at);
  return Math.hypot(spot.x - at.x, spot.y - at.y);
}

/** How far a point is from the line between two others. */
function away(from: Spot, a: Spot, b: Spot): number {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const along = length > 0 ? Math.min(1, Math.max(0, ((from.x - a.x) * dx + (from.y - a.y) * dy) / length)) : 0;
  return Math.hypot(a.x + dx * along - from.x, a.y + dy * along - from.y);
}
