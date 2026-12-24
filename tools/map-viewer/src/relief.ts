// The ground with its heights: triangles to draw, and how high it is at a point.

import { walls, type Line, type Piece } from "./ground";

/** Of a piece: points in rows with the same distances, from the upper side to the lower one, each from left to right. */
export interface Heights {
  columns: number;
  all: (number | null)[];
}

/** Numbers for each corner of a triangle: x, y, z, how light it is, and which ground it is on: see `Ground`. */
export const CORNER = 5;

/** The main level, one above or below it, what cannot be reached, and the edge of all of them. */
const enum Ground { Main, Upper, Beyond, Edge }

/** So deep the sides under the edge of the ground go. */
const DEPTH = 120;
/** Pieces beside each other have their points at other places, so tiny gaps stay between them. This much under each piece hides them. */
const HEM = 20;
/** The edge of the ground is a strip as wide as this on both sides of the wall, a little above the ground. */
const RIM = 35;
const RIM_HEIGHT = 6;
/** Slopes are lit as if they were this much steeper, so that gentle ones can be seen too. */
const STEEPER = 2;
/** Pieces are looked up by squares of this size. */
const SQUARE = 500;

interface Shape extends Piece {
  ground: Ground;
  columns: number;
  rows: number;
  heights: number[];
}

export class Relief {
  readonly triangles: Float32Array;
  readonly edges: Float32Array;
  /** So many numbers of both come first and are of ground that can be reached. */
  readonly reachable: { triangles: number; edges: number };
  private readonly squares = new Map<string, Shape[]>();
  private readonly shapes: Shape[];

  constructor(
    pieces: ReadonlyMap<number, Piece>,
    links: [number, number][],
    heights: ReadonlyMap<number, Heights>,
    beyond: ReadonlySet<number> = new Set(),
  ) {
    this.shapes = shapes(pieces, links, heights, beyond);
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
    const edges: number[] = [];
    const add = (isBeyond: boolean) => {
      for (const shape of this.shapes) if ((shape.ground === Ground.Beyond) === isBeyond) surface(shape, triangles);
      const some = new Map([...pieces].filter(([place]) => beyond.has(place) === isBeyond));
      for (const wall of walls(some, links)) {
        this.side(wall, isBeyond ? Ground.Beyond : levelOf(wall), triangles, edges);
      }
    };
    add(false);
    this.reachable = { triangles: triangles.length, edges: edges.length };
    add(true);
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
    for (const shape of this.shapes) {
      const [away, there] = nearest(shape, x, y);
      if (away < least) [least, height] = [away, there];
    }
    return height;
  }

  /** A wall under the edge of the ground, so that one sees which part is higher. */
  private side(wall: Line, ground: Ground, triangles: number[], edges: number[]) {
    const length = Math.hypot(wall.x2 - wall.x1, wall.y2 - wall.y1);
    const steps = Math.max(1, Math.ceil(length / 150));
    const at = (step: number) => {
      const x = wall.x1 + ((wall.x2 - wall.x1) * step) / steps;
      const y = wall.y1 + ((wall.y2 - wall.y1) * step) / steps;
      return [x, y, this.heightNear(x, y, wall.plane)] as const;
    };
    // Sides to the north and south are a little lighter than those to the east and west
    const light = 0.45 + (0.15 * Math.abs(wall.x2 - wall.x1)) / Math.max(1, length);
    const [sx, sy] = [(-(wall.y2 - wall.y1) / Math.max(1, length)) * RIM, ((wall.x2 - wall.x1) / Math.max(1, length)) * RIM];
    // Beside the ground it is as high as at the wall
    const rim = ([x, y, z]: readonly [number, number, number], side: number) => {
      const [rx, ry] = [x + sx * side, y + sy * side];
      return [rx, ry, Math.max(z, this.heightAt(rx, ry, wall.plane) ?? z) + RIM_HEIGHT] as const;
    };
    let [ax, ay, az] = at(0);
    for (let step = 1; step <= steps; step++) {
      const [bx, by, bz] = at(step);
      const corner = (x: number, y: number, z: number) => triangles.push(x, y, z, light, ground);
      corner(ax, ay, az);
      corner(bx, by, bz);
      corner(ax, ay, az - DEPTH);
      corner(bx, by, bz);
      corner(bx, by, bz - DEPTH);
      corner(ax, ay, az - DEPTH);
      edges.push(ax, ay, az, bx, by, bz);
      const [a, b] = [[ax, ay, az] as const, [bx, by, bz] as const];
      const [a1, a2, b1, b2] = [rim(a, -1), rim(a, 1), rim(b, -1), rim(b, 1)];
      const [am, bm] = [rim(a, 0), rim(b, 0)];
      for (const [x, y, z] of [a1, b1, am, b1, bm, am, am, bm, a2, bm, b2, a2]) triangles.push(x, y, z, 1, Ground.Edge);
      [ax, ay, az] = [bx, by, bz];
    }
  }
}

const levelOf = (at: { plane: number }) => (at.plane === 0 ? Ground.Main : Ground.Upper);

const average = (all: number[]) => all.reduce((sum, one) => sum + one, 0) / Math.max(1, all.length);

/**
 * Where the game knew no height, that of the rest of the piece stands for it. Of some bridges it knows none at all: they get
 * an even way between the places where they meet pieces with heights.
 */
function shapes(
  pieces: ReadonlyMap<number, Piece>,
  links: [number, number][],
  heights: ReadonlyMap<number, Heights>,
  beyond: ReadonlySet<number>,
): Shape[] {
  const beside = new Map<number, number[]>();
  for (const [one, other] of links) {
    beside.set(one, [...(beside.get(one) ?? []), other]);
    beside.set(other, [...(beside.get(other) ?? []), one]);
  }
  const settled = new Map<number, Shape>();
  const missing = new Map<number, Shape>();
  for (const [place, piece] of pieces) {
    const found = heights.get(place);
    const ground = beyond.has(place) ? Ground.Beyond : levelOf(piece);
    const known = found?.all.filter((height) => height !== null) ?? [];
    const columns = found?.columns ?? 0;
    const rows = columns > 0 ? found!.all.length / columns : 0;
    const fits = columns >= 2 && rows >= 2 && Number.isInteger(rows);
    if (fits && known.length > 0) {
      const mean = average(known);
      settled.set(place, { ...piece, ground, columns, rows, heights: found!.all.map((height) => height ?? mean) });
    } else {
      const size = fits ? { columns, rows } : { columns: 2, rows: 2 };
      missing.set(place, { ...piece, ground, ...size, heights: [] });
    }
  }
  const mean = average([...settled.values()].map((shape) => average(shape.heights)));
  const seen = new Set<number>();
  for (const first of missing.keys()) {
    if (seen.has(first)) continue;
    seen.add(first);
    // All that are linked to each other, such as the parts of one bridge
    const together = [first];
    const ends: [number, number, number][] = [];
    for (const place of together) {
      for (const other of beside.get(place) ?? []) {
        const known = settled.get(other);
        if (known) ends.push(...meeting(missing.get(place)!, known));
        else if (missing.has(other) && !seen.has(other)) {
          seen.add(other);
          together.push(other);
        }
      }
    }
    for (const place of together) {
      const shape = missing.get(place)!;
      for (let i = 0; i < shape.rows * shape.columns; i++) {
        const [x, y] = spot(shape, Math.floor(i / shape.columns), i % shape.columns);
        let [sum, weights] = [0, 0];
        for (const [ex, ey, height] of ends) {
          const weight = 1 / (Math.hypot(ex - x, ey - y) + 1);
          sum += height * weight;
          weights += weight;
        }
        shape.heights.push(weights > 0 ? sum / weights : mean);
      }
    }
  }
  return [...pieces.keys()].map((place) => (settled.get(place) ?? missing.get(place))!);
}

/** The points where a piece touches one with heights, and how high that is there. */
function meeting(piece: Shape, known: Shape): [number, number, number][] {
  const edge = { ...piece, rows: 3, columns: 3 };
  const points = [0, 1, 2, 3, 5, 6, 7, 8].map((i) => {
    const [x, y] = spot(edge, Math.floor(i / 3), i % 3);
    const [away, height] = nearest(known, x, y);
    return { x, y, away, height };
  });
  const least = Math.min(...points.map((point) => point.away));
  return points.filter((point) => point.away <= least + 1).map((point) => [point.x, point.y, point.height]);
}

/** Where a recorded point of a piece is. */
function spot(s: Piece & { rows: number; columns: number }, row: number, column: number): [number, number] {
  const down = row / (s.rows - 1);
  const left = s.topLeft + (s.bottomLeft - s.topLeft) * down;
  const right = s.topRight + (s.bottomRight - s.topRight) * down;
  return [left + ((right - left) * column) / (s.columns - 1), s.top + (s.bottom - s.top) * down];
}

/** How far a piece is from a point, and its height where it is nearest, looked for at the same `y` if it has it. */
function nearest(s: Shape, x: number, y: number): [number, number] {
  const py = Math.max(s.bottom, Math.min(y, s.top));
  const down = s.top > s.bottom ? (s.top - py) / (s.top - s.bottom) : 0;
  const left = s.topLeft + (s.bottomLeft - s.topLeft) * down;
  const right = s.topRight + (s.bottomRight - s.topRight) * down;
  const px = Math.max(left, Math.min(x, right));
  return [Math.hypot(px - x, py - y), on(s, px, py) ?? average(s.heights)];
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
  const at = (row: number, column: number) => [...spot(s, row, column), s.heights[row * s.columns + column]!] as const;
  type Corner = ReturnType<typeof at>;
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
    for (const [x, y, z] of [a, b, c]) triangles.push(x, y, z, 0.4 + 0.85 * light, s.ground);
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
    for (const [x, y, z] of [a, b, under(a), b, under(b), under(a)]) triangles.push(x!, y!, z!, 0.95, s.ground);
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
