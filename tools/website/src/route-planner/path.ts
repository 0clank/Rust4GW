// The way on foot between two points of a map, around walls. The bots go straight from point to point, so a click far away has to become
// several points.

import type { Floor } from "../site/data";
import type { Point } from "./way";

/** Which parts of a map one can walk on, as squares from the south-west corner on. */
export interface Grid {
  west: number;
  south: number;
  /** The side of a square. */
  size: number;
  columns: number;
  rows: number;
  /** 0 where nobody can walk, and otherwise how many squares it is to the next wall, up to [`FAR`]. */
  room: Uint8Array;
}

/** From here on it makes no difference how far away the wall is. */
const FAR = 3;
/** Straight ahead, and each corner costs a little more. */
const STEPS = [-1, 0, 1].flatMap((up) => [-1, 0, 1].map((right) => ({ up, right, length: Math.hypot(up, right) }))).filter((it) => it.length > 0);
/** Along a wall it is as if the way were so much longer, by the room beside it. */
const COSTS = [Infinity, 4, 1.6, 1];

export function gridFrom(isGround: (column: number, row: number) => boolean, { columns, rows, ...place }: Omit<Grid, "room">): Grid {
  const room = new Uint8Array(columns * rows);
  for (let row = 0; row < rows; row++) for (let column = 0; column < columns; column++) if (isGround(column, row)) room[row * columns + column] = FAR;
  // A wall takes room from all squares around it, and those from the next ones
  for (let level = 1; level < FAR; level++) {
    const before = room.slice();
    const at = (column: number, row: number) => (column < 0 || row < 0 || column >= columns || row >= rows ? 0 : before[row * columns + column]!);
    for (let row = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++) {
        if (at(column, row) === FAR && STEPS.some(({ up, right }) => at(column + right, row + up) < level)) room[row * columns + column] = level;
      }
    }
  }
  return { ...place, columns, rows, room };
}

export function gridOf({ runs, ...place }: Floor): Grid {
  const ground = new Uint8Array(place.columns * place.rows);
  let at = 0;
  for (const [index, length] of runs.entries()) {
    if (index % 2 === 1) ground.fill(1, at, at + length);
    at += length;
  }
  return gridFrom((column, row) => ground[row * place.columns + column] === 1, place);
}

/** The square at a point, or the nearest one that one can walk on. */
function squareAt({ west, south, size, columns, rows, room }: Grid, [x, y]: Point): number | null {
  const column = Math.floor((x - west) / size);
  const row = Math.floor((y - south) / size);
  const most = 12;
  let best: { square: number; away: number } | null = null;
  for (let up = -most; up <= most; up++) {
    for (let right = -most; right <= most; right++) {
      const [ownColumn, ownRow] = [column + right, row + up];
      if (ownColumn < 0 || ownRow < 0 || ownColumn >= columns || ownRow >= rows) continue;
      const square = ownRow * columns + ownColumn;
      const away = Math.hypot(up, right);
      if (room[square]! > 0 && away < (best?.away ?? Infinity)) best = { square, away };
    }
  }
  return best?.square ?? null;
}

/** Whether one can stand at a point, or right beside it. */
export const isGround = (grid: Grid, at: Point): boolean => squareAt(grid, at) !== null;

/** Those that cost least first. */
class Queue {
  private readonly all: [cost: number, square: number][] = [];

  push(cost: number, square: number) {
    const { all } = this;
    let at = all.push([cost, square]) - 1;
    while (at > 0) {
      const above = (at - 1) >> 1;
      if (all[above]![0] <= cost) break;
      [all[at], all[above]] = [all[above]!, all[at]!];
      at = above;
    }
  }

  pop(): number | undefined {
    const { all } = this;
    const first = all[0];
    const last = all.pop();
    if (all.length > 0 && last) {
      all[0] = last;
      for (let at = 0; ; ) {
        const below = [2 * at + 1, 2 * at + 2].filter((it) => it < all.length).sort((a, b) => all[a]![0] - all[b]![0])[0];
        if (below === undefined || all[below]![0] >= all[at]![0]) break;
        [all[at], all[below]] = [all[below]!, all[at]!];
        at = below;
      }
    }
    return first?.[1];
  }
}

/** Whether one can go straight from one square to the other, with some room beside it where there is any. */
function isStraight({ columns, room }: Grid, from: number, to: number): boolean {
  const [x, y, toX, toY] = [from % columns, Math.floor(from / columns), to % columns, Math.floor(to / columns)];
  const count = 2 * Math.max(Math.abs(toX - x), Math.abs(toY - y));
  const least = Math.min(2, room[from]!, room[to]!);
  for (let step = 1; step < count; step++) {
    const [column, row] = [Math.round(x + ((toX - x) * step) / count), Math.round(y + ((toY - y) * step) / count)];
    if (room[row * columns + column]! < least) return false;
  }
  return true;
}

/** The points to go to one after the other, without the first one. `null` if there is no way. */
export function wayBetween(grid: Grid, from: Point, to: Point): Point[] | null {
  const { west, south, size, columns, rows, room } = grid;
  const [start, end] = [squareAt(grid, from), squareAt(grid, to)];
  if (start === null || end === null) return null;
  const [endColumn, endRow] = [end % columns, Math.floor(end / columns)];
  const left = (square: number) => Math.hypot((square % columns) - endColumn, Math.floor(square / columns) - endRow);
  const costs = new Float64Array(columns * rows).fill(Infinity);
  const before = new Int32Array(columns * rows).fill(-1);
  costs[start] = 0;
  const queue = new Queue();
  queue.push(left(start), start);
  for (let square = queue.pop(); square !== undefined && square !== end; square = queue.pop()) {
    const [column, row] = [square % columns, Math.floor(square / columns)];
    for (const { up, right, length } of STEPS) {
      const [nextColumn, nextRow] = [column + right, row + up];
      if (nextColumn < 0 || nextRow < 0 || nextColumn >= columns || nextRow >= rows) continue;
      const next = nextRow * columns + nextColumn;
      const cost = costs[square]! + length * COSTS[room[next]!]!;
      if (cost >= costs[next]!) continue;
      costs[next] = cost;
      before[next] = square;
      queue.push(cost + left(next), next);
    }
  }
  if (costs[end] === Infinity) return null;
  const squares: number[] = [];
  for (let square = end; square !== -1; square = before[square]!) squares.unshift(square);
  // Only the corners are needed
  const corners: number[] = [];
  for (let at = 0; at < squares.length - 1; ) {
    let next = squares.length - 1;
    while (next > at + 1 && !isStraight(grid, squares[at]!, squares[next]!)) next -= 1;
    corners.push(squares[next]!);
    at = next;
  }
  const middle = (square: number): Point => [Math.round(west + ((square % columns) + 0.5) * size), Math.round(south + (Math.floor(square / columns) + 0.5) * size)];
  // The last one is where somebody wants to go, if one can stand there
  const inside = Math.floor((to[0] - west) / size) === endColumn && Math.floor((to[1] - south) / size) === endRow;
  return [...corners.slice(0, -1).map(middle), inside ? to : middle(end)];
}

/** The part of a way that ends so far before its end, and nothing of it if it is shorter. */
export function until(from: Point, way: readonly Point[], before: number): Point[] {
  const end = way.at(-1) ?? from;
  const points = [from, ...way];
  const isFar = ([x, y]: Point) => Math.hypot(x - end[0], y - end[1]) > before;
  const last = points.findLastIndex(isFar);
  if (last < 0) return [];
  const [[x, y], [toX, toY]] = [points[last]!, points[last + 1]!];
  // Closer and closer to where it gets too close
  let [low, high] = [0, 1];
  const at = (part: number): Point => [x + (toX - x) * part, y + (toY - y) * part];
  for (let step = 0; step < 12; step++) {
    const middle = (low + high) / 2;
    if (isFar(at(middle))) low = middle;
    else high = middle;
  }
  const [stopX, stopY] = at(low);
  return [...points.slice(1, last + 1), [Math.round(stopX), Math.round(stopY)]];
}

/** Closer than this to an exit, one can be through it already. */
const CLOSE = 300;
/** From here on a bot goes straight to the exit and through it. */
const STRAIGHT = 1_500;

/** The part of a way that ends before an exit, from where it is only straight ahead. */
export function toExit(from: Point, way: readonly Point[], exit: Point): Point[] {
  const away = ([x, y]: Point) => Math.hypot(x - exit[0], y - exit[1]);
  const corners = way.slice(0, -1);
  while (corners.length > 0 && away(corners.at(-1)!) < CLOSE) corners.pop();
  const last = corners.at(-1) ?? from;
  return away(last) > STRAIGHT ? [...corners, ...until(last, [exit], STRAIGHT)] : corners;
}
