// The ground with its heights: triangles to draw, and how high it is at a point.

import { walls, type Piece } from "./ground";

/** Of a piece: points in rows with the same distances, from the upper side to the lower one, each from left to right. */
export interface Heights {
  columns: number;
  all: (number | null)[];
}

/** Numbers for each corner of a triangle: x, y, z, how light it is, and whether it is on an upper level. */
export const CORNER = 5;

/** So deep the sides under the edge of the ground go. */
const DEPTH = 120;
/** Pieces beside each other have their points at other places, so tiny gaps stay between them. This much under each piece hides them. */
const HEM = 20;
/** Slopes are lit as if they were this much steeper, so that gentle ones can be seen too. */
const STEEPER = 2;
/** Pieces are looked up by squares of this size. */
const SQUARE = 500;

interface Shape extends Piece {
  columns: number;
  rows: number;
  heights: number[];
}

export class Relief {
  readonly triangles: Float32Array;
  readonly edges: Float32Array;
  private readonly squares = new Map<string, Shape[]>();
  private readonly shapes: Shape[];

  constructor(pieces: ReadonlyMap<number, Piece>, links: [number, number][], heights: ReadonlyMap<number, Heights>) {
    this.shapes = shapes(pieces, links, heights);
    for (const shape of this.shapes) {
      const [left, right] = [Math.min(shape.topLeft, shape.bottomLeft), Math.max(shape.topRight, shape.bottomRight)];
      for (let x = Math.floor(left / SQUARE); x <= Math.floor(right / SQUARE); x++) {
        for (let y = Math.floor(shape.bottom / SQUARE); y <= Math.floor(shape.top / SQUARE); y++) {
          const key = `${x} ${y}`;
          const there = this.squares.get(key);
          if (there) there.push(shape);
          else this.squares.set(key, [shape]);
        }
      }
    }
    const triangles: number[] = [];
    for (const shape of this.shapes) surface(shape, triangles);
    const edges: number[] = [];
    for (const wall of walls(pieces, links)) this.side(wall, triangles, edges);
    this.triangles = new Float32Array(triangles);
    this.edges = new Float32Array(edges);
  }

  /** The height on that level, or else on the highest one there. Beside the ground there is none. */
  heightAt(x: number, y: number, plane?: number): number | undefined {
    let best: number | undefined;
    for (const shape of this.squares.get(`${Math.floor(x / SQUARE)} ${Math.floor(y / SQUARE)}`) ?? []) {
      const height = on(shape, x, y);
      if (height === undefined) continue;
      if (shape.plane === plane) return height;
      if (best === undefined || height > best) best = height;
    }
    return best;
  }

  /** The same, and beside the ground the height of the nearest piece: marks can stand a little off it. */
  heightNear(x: number, y: number, plane?: number): number {
    const there = this.heightAt(x, y, plane);
    if (there !== undefined) return there;
    let [least, height] = [Infinity, 0];
    for (const s of this.shapes) {
      const px = Math.max(Math.min(s.topLeft, s.bottomLeft), Math.min(x, Math.max(s.topRight, s.bottomRight)));
      const away = Math.hypot(px - x, Math.max(s.bottom, Math.min(y, s.top)) - y);
      if (away < least) [least, height] = [away, average(s.heights)];
    }
    return height;
  }

  /** A wall under the edge of the ground, so that one sees which part is higher. */
  private side(wall: { plane: number; x1: number; y1: number; x2: number; y2: number }, triangles: number[], edges: number[]) {
    const length = Math.hypot(wall.x2 - wall.x1, wall.y2 - wall.y1);
    const steps = Math.max(1, Math.ceil(length / 150));
    const at = (step: number) => {
      const x = wall.x1 + ((wall.x2 - wall.x1) * step) / steps;
      const y = wall.y1 + ((wall.y2 - wall.y1) * step) / steps;
      return [x, y, this.heightNear(x, y, wall.plane)] as const;
    };
    const upper = wall.plane === 0 ? 0 : 1;
    // Sides to the north and south are a little lighter than those to the east and west
    const light = 0.45 + (0.15 * Math.abs(wall.x2 - wall.x1)) / Math.max(1, length);
    let [ax, ay, az] = at(0);
    for (let step = 1; step <= steps; step++) {
      const [bx, by, bz] = at(step);
      const corner = (x: number, y: number, z: number) => triangles.push(x, y, z, light, upper);
      corner(ax, ay, az);
      corner(bx, by, bz);
      corner(ax, ay, az - DEPTH);
      corner(bx, by, bz);
      corner(bx, by, bz - DEPTH);
      corner(ax, ay, az - DEPTH);
      edges.push(ax, ay, az, bx, by, bz);
      [ax, ay, az] = [bx, by, bz];
    }
  }
}

const average = (all: number[]) => all.reduce((sum, one) => sum + one, 0) / Math.max(1, all.length);

/** Where the game knew no height, that of the rest of the piece stands for it, or else that of the pieces beside it. */
function shapes(pieces: ReadonlyMap<number, Piece>, links: [number, number][], heights: ReadonlyMap<number, Heights>): Shape[] {
  const known = (place: number) => heights.get(place)?.all.filter((height) => height !== null) ?? [];
  const means = new Map<number, number>();
  for (const place of pieces.keys()) if (known(place).length > 0) means.set(place, average(known(place)));
  const beside = new Map<number, number[]>();
  for (const [one, other] of links) {
    beside.set(one, [...(beside.get(one) ?? []), other]);
    beside.set(other, [...(beside.get(other) ?? []), one]);
  }
  const reached = [...means.keys()];
  for (const place of reached) {
    for (const other of beside.get(place) ?? []) {
      if (means.has(other)) continue;
      means.set(other, means.get(place)!);
      reached.push(other);
    }
  }
  const all = average([...means.values()]);
  return [...pieces].map(([place, piece]) => {
    const found = heights.get(place);
    const mean = means.get(place) ?? all;
    const columns = found?.columns ?? 0;
    const rows = columns > 0 ? found!.all.length / columns : 0;
    if (columns < 2 || rows < 2 || !Number.isInteger(rows)) {
      return { ...piece, columns: 2, rows: 2, heights: [mean, mean, mean, mean] };
    }
    return { ...piece, columns, rows, heights: found!.all.map((height) => height ?? mean) };
  });
}

/** The height of a piece at a point, undefined beside it. */
function on(s: Shape, x: number, y: number): number | undefined {
  if (y < s.bottom || y > s.top || s.top === s.bottom) return undefined;
  const down = (s.top - y) / (s.top - s.bottom);
  const left = s.topLeft + (s.bottomLeft - s.topLeft) * down;
  const right = s.topRight + (s.bottomRight - s.topRight) * down;
  // Corners are rounded to whole numbers
  if (x < left - 1 || x > right + 1) return undefined;
  const part = right > left ? Math.min(1, Math.max(0, (x - left) / (right - left))) : 0;
  const [row, column] = [down * (s.rows - 1), part * (s.columns - 1)];
  const [r, c] = [Math.min(s.rows - 2, Math.floor(row)), Math.min(s.columns - 2, Math.floor(column))];
  const height = (i: number, j: number) => s.heights[(r + i) * s.columns + c + j]!;
  const upper = height(0, 0) + (height(0, 1) - height(0, 0)) * (column - c);
  const lower = height(1, 0) + (height(1, 1) - height(1, 0)) * (column - c);
  return upper + (lower - upper) * (row - r);
}

function surface(s: Shape, triangles: number[]) {
  const at = (row: number, column: number) => {
    const down = row / (s.rows - 1);
    const left = s.topLeft + (s.bottomLeft - s.topLeft) * down;
    const right = s.topRight + (s.bottomRight - s.topRight) * down;
    return [left + ((right - left) * column) / (s.columns - 1), s.top + (s.bottom - s.top) * down, s.heights[row * s.columns + column]!] as const;
  };
  type Corner = ReturnType<typeof at>;
  const upper = s.plane === 0 ? 0 : 1;
  const add = (a: Corner, b: Corner, c: Corner) => {
    const [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], (b[2] - a[2]) * STEEPER];
    const [vx, vy, vz] = [c[0] - a[0], c[1] - a[1], (c[2] - a[2]) * STEEPER];
    let [nx, ny, nz] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const length = Math.hypot(nx, ny, nz);
    // A side of the piece can be a single point
    if (length === 0) return;
    if (nz < 0) [nx, ny, nz] = [-nx, -ny, -nz];
    // The light comes from the north west, as on most maps
    const light = Math.max(0, (-0.5 * nx + 0.5 * ny + 0.707 * nz) / length);
    for (const [x, y, z] of [a, b, c]) triangles.push(x, y, z, 0.4 + 0.85 * light, upper);
  };
  for (let row = 0; row + 1 < s.rows; row++) {
    for (let column = 0; column + 1 < s.columns; column++) {
      const [a, b, c, d] = [at(row, column), at(row, column + 1), at(row + 1, column), at(row + 1, column + 1)];
      add(a, b, c);
      add(b, d, c);
    }
  }
  const hem = (a: Corner, b: Corner) => {
    const under = (c: Corner) => [c[0], c[1], c[2] - HEM] as const;
    for (const [x, y, z] of [a, b, under(a), b, under(b), under(a)]) triangles.push(x!, y!, z!, 0.95, upper);
  };
  for (let column = 0; column + 1 < s.columns; column++) {
    hem(at(0, column), at(0, column + 1));
    hem(at(s.rows - 1, column), at(s.rows - 1, column + 1));
  }
  for (let row = 0; row + 1 < s.rows; row++) {
    hem(at(row, 0), at(row + 1, 0));
    hem(at(row, s.columns - 1), at(row + 1, s.columns - 1));
  }
}
