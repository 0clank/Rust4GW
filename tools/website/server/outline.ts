// A small picture of the ground of a map: its shape, traced around cells. The map viewer draws each piece, which is far more.

import type { Piece } from "../src/map-viewer/ground";
import { distance as far, splitAt } from "../src/map-viewer/portal";
import { partsOf } from "../src/map-viewer/reach";
import type { GameMap } from "../src/map-viewer/world";
import type { Floor, Outline } from "../src/site/data";

/** So many cells the longer side of a map has. */
const CELLS = 240;

type Point = [x: number, y: number];

/** `null` without any ground. */
export function outlineOf(pieces: Piece[], cells = CELLS): Outline | null {
  const solid = pieces.filter((it) => it.top > it.bottom);
  if (solid.length === 0) return null;
  const least = (of: (piece: Piece) => number) => solid.reduce((a, it) => Math.min(a, of(it)), Infinity);
  const west = least((it) => Math.min(it.topLeft, it.bottomLeft));
  const east = -least((it) => -Math.max(it.topRight, it.bottomRight));
  const south = least((it) => it.bottom);
  const north = -least((it) => -it.top);
  const cell = Math.max(1, Math.ceil(Math.max(east - west, north - south) / cells));
  // One empty cell all around, so that every shape is closed
  const columns = Math.ceil((east - west) / cell) + 2;
  const lines = Math.ceil((north - south) / cell) + 2;
  const filled = new Uint8Array(columns * lines);
  for (const { top, topLeft, topRight, bottom, bottomLeft, bottomRight } of solid) {
    // A piece that is thinner than a cell counts too, or narrow ways would have holes
    const [low, high] = [Math.floor((bottom - south) / cell), Math.ceil((top - south) / cell)];
    for (let line = low; line < high; line++) {
      const y = Math.min(top, Math.max(bottom, south + (line + 0.5) * cell));
      const up = (y - bottom) / (top - bottom);
      const left = Math.floor((bottomLeft + (topLeft - bottomLeft) * up - west) / cell);
      const right = Math.max(left + 1, Math.ceil((bottomRight + (topRight - bottomRight) * up - west) / cell));
      filled.fill(1, (line + 1) * columns + left + 1, (line + 1) * columns + Math.min(columns - 1, right + 1));
    }
  }
  const at = ([x, y]: Point): string => `${Math.round(west + (x - 1) * cell)} ${Math.round(south + (y - 1) * cell)}`;
  const path = traced(filled, columns).map((shape) => `M${simple(shape).map(at).join("L")}Z`).join("");
  return { west: Math.round(west), south: Math.round(south), east: Math.round(east), north: Math.round(north), path };
}

/** The ways of our bots are looked at so often. */
const EVERY = 200;
/** Whoever is out of the map for less than this is only on the way through an exit. */
const THROUGH = 1_000;

/** The ground that a map seems not to have, but that somebody walks on along these lines: up to its next exits. */
export function walkedOn({ pieces, links, exits, beyond }: Pick<GameMap, "pieces" | "links" | "exits" | "beyond">, lines: readonly Point[][]): Piece[] {
  if (beyond.size === 0) return [];
  const isAt = (piece: Piece, [x, y]: Point) => y >= piece.bottom && y <= piece.top && far(piece, { x, y }) === 0;
  const inside = [...pieces].filter(([place]) => !beyond.has(place)).map(([, piece]) => piece);
  const outside = lines.flatMap(alongside).filter((at) => !inside.some((piece) => isAt(piece, at)));
  const isMuch = (points: readonly Point[]) => points.length * EVERY >= THROUGH;
  if (!isMuch(outside)) return [];
  const ground = splitAt(pieces, links, exits);
  return partsOf(ground).flatMap((part) => {
    const own = [...part.places].map((place) => ground.pieces.get(place)!);
    return isMuch(outside.filter((at) => own.some((piece) => isAt(piece, at)))) ? own : [];
  });
}

/** Points on a line, one after each stretch of this length. */
function alongside(line: readonly Point[]): Point[] {
  return line.slice(1).flatMap(([toX, toY], at) => {
    const [x, y] = line[at]!;
    const count = Math.ceil(Math.hypot(toX - x, toY - y) / EVERY);
    return Array.from({ length: count }, (_, step): Point => [x + ((toX - x) * step) / count, y + ((toY - y) * step) / count]);
  });
}

/** The edges between filled and empty cells, joined to closed shapes. What is filled is always on the left. */
function traced(filled: Uint8Array, columns: number): Point[][] {
  const next = new Map<number, number[]>();
  const wide = columns + 1;
  const add = (x1: number, y1: number, x2: number, y2: number) => {
    const from = y1 * wide + x1;
    next.set(from, [...(next.get(from) ?? []), y2 * wide + x2]);
  };
  for (let place = 0; place < filled.length; place++) {
    if (!filled[place]) continue;
    const [x, y] = [place % columns, Math.floor(place / columns)];
    if (!filled[place - columns]) add(x, y, x + 1, y);
    if (!filled[place + 1]) add(x + 1, y, x + 1, y + 1);
    if (!filled[place + columns]) add(x + 1, y + 1, x, y + 1);
    if (!filled[place - 1]) add(x, y + 1, x, y);
  }
  const shapes: Point[][] = [];
  for (const [start, ways] of next) {
    while (ways.length > 0) {
      const shape: Point[] = [];
      let here = start;
      do {
        shape.push([here % wide, Math.floor(here / wide)]);
        here = next.get(here)!.pop()!;
      } while (here !== start);
      shapes.push(shape);
    }
  }
  return shapes;
}

/** Without the points that hardly change the shape. */
function simple(shape: Point[]): Point[] {
  const far = shape.reduce((best, it, at) => (distance(it, shape[0]!) > distance(shape[best]!, shape[0]!) ? at : best), 0);
  return [...thinned(shape.slice(0, far + 1)), ...thinned([...shape.slice(far), shape[0]!])];
}

const distance = ([x1, y1]: Point, [x2, y2]: Point) => Math.hypot(x2 - x1, y2 - y1);

/** So far, in cells, the shape may be from the real one: the steps between cells are gone, and nothing else. */
const TOLERANCE = 0.8;

/** The way of Douglas and Peucker, without the last point. */
function thinned(line: Point[]): Point[] {
  const [first, last] = [line[0]!, line.at(-1)!];
  const [dx, dy] = [last[0] - first[0], last[1] - first[1]];
  const length = Math.hypot(dx, dy);
  let [worst, most] = [0, TOLERANCE];
  for (let at = 1; at < line.length - 1; at++) {
    const [x, y] = line[at]!;
    const away = length === 0 ? distance(line[at]!, first) : Math.abs((x - first[0]) * dy - (y - first[1]) * dx) / length;
    if (away > most) [worst, most] = [at, away];
  }
  return worst === 0 ? [first] : [...thinned(line.slice(0, worst + 1)), ...thinned(line.slice(worst))];
}

/** The side of a square of a floor. The narrowest ways are about twice as wide. */
const SQUARE = 60;

/** Where one can walk, more exact than the outline: a square is ground if its middle is on a piece. */
export function floorOf(pieces: readonly Piece[], size = SQUARE): Floor {
  const solid = pieces.filter((it) => it.top > it.bottom);
  const least = (of: (piece: Piece) => number) => solid.reduce((a, it) => Math.min(a, of(it)), Infinity);
  const west = Math.floor(least((it) => Math.min(it.topLeft, it.bottomLeft)));
  const south = Math.floor(least((it) => it.bottom));
  const columns = Math.ceil((-least((it) => -Math.max(it.topRight, it.bottomRight)) - west) / size);
  const rows = Math.ceil((-least((it) => -it.top) - south) / size);
  const filled = new Uint8Array(columns * rows);
  for (const { top, topLeft, topRight, bottom, bottomLeft, bottomRight } of solid) {
    // From the first middle that is inside to the last one
    const from = (value: number, start: number) => Math.max(0, Math.ceil((value - start) / size - 0.5));
    for (let row = from(bottom, south); row < Math.min(rows, from(top, south)); row++) {
      const up = (south + (row + 0.5) * size - bottom) / (top - bottom);
      const left = from(bottomLeft + (topLeft - bottomLeft) * up, west);
      const right = from(bottomRight + (topRight - bottomRight) * up, west);
      if (right > left) filled.fill(1, row * columns + left, row * columns + Math.min(columns, right));
    }
  }
  const runs: number[] = [0];
  for (let at = 0, is = 0; at < filled.length; at++) {
    if (filled[at] !== is) {
      runs.push(0);
      is = filled[at]!;
    }
    runs[runs.length - 1]! += 1;
  }
  return { west, south, size, columns, rows, runs };
}
