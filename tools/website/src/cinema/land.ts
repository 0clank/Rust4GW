// The land of a film: how high it is, what stands on it, and where one can walk. All of it is worked out once from the file of the server.

import type { Piece } from "../map-viewer/ground";
import { heightAt, heightsOf, STEP, type Landscape } from "../map-viewer/landscape";
import { Relief } from "../map-viewer/relief";
import { BOX, type Stage } from "./film";

/** A wall, a rock or the like. The axes go along its length, its width and its height, and are 1 long. */
export interface Box {
  at: Triple;
  /** Half of its size along each axis. */
  half: Triple;
  axes: [Triple, Triple, Triple];
}
export type Triple = [number, number, number];

/** A door, as a wall across the way. */
export interface Gate {
  plane: number;
  at: Triple;
  /** Where the wall goes to, from the east to the north. */
  angle: number;
  length: number;
}

/** Boxes are looked up by squares of this size. */
const SQUARE = 400;
/** A bridge can be so far from where its ends let expect it. A wall beside it is higher. */
const NEAR = 260;
/** Units of a picture that tells where one can walk. */
const CELL = 48;

/** First rolled, then pitched, then yawed: world/props.db */
export function boxOf([x, y, z, length, width, height, yaw, pitch, roll]: readonly number[]): Box {
  const of = (degrees: number) => [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)] as const;
  const [[sy, cy], [sp, cp], [sr, cr]] = [of(yaw!), of(pitch!), of(roll!)];
  return {
    at: [x!, y!, z!],
    half: [length! / 2, width! / 2, height! / 2],
    axes: [
      [cy * cp, sy * cp, -sp],
      [cy * sp * sr - sy * cr, sy * sp * sr + cy * cr, cp * sr],
      [cy * sp * cr + sy * sr, sy * sp * cr - cy * sr, cp * cr],
    ],
  };
}

/** How high the top of a box is over a point, or nothing if it is not there. */
export function topOf({ at, half, axes }: Box, x: number, y: number): number | null {
  let [low, high] = [-Infinity, Infinity];
  for (const [i, [ax, ay, az]] of axes.entries()) {
    const beside = (x - at[0]) * ax + (y - at[1]) * ay;
    if (Math.abs(az) < 1e-6) {
      if (Math.abs(beside) > half[i]!) return null;
      continue;
    }
    const [one, other] = [(-half[i]! - beside) / az, (half[i]! - beside) / az];
    low = Math.max(low, Math.min(one, other));
    high = Math.min(high, Math.max(one, other));
  }
  return low < high ? at[2] + high : null;
}

const pieceOf = ([plane, top, topLeft, topRight, bottom, bottomLeft, bottomRight]: Stage["pieces"][number]): Piece => ({
  plane, top, topLeft, topRight, bottom, bottomLeft, bottomRight,
});

export class Land {
  readonly region: string | null;
  readonly west: number;
  readonly north: number;
  readonly columns: number;
  readonly rows: number;
  readonly heights: Int16Array;
  readonly boxes: Box[];
  private readonly place: Landscape;
  private readonly relief: Relief;
  private readonly squares = new Map<string, Box[]>();

  constructor(stage: Stage) {
    const { west, north, columns, terrain } = stage;
    [this.region, this.west, this.north, this.columns] = [stage.region, west, north, columns];
    this.heights = new Int16Array(terrain.length);
    for (let at = 0; at < terrain.length; at++) this.heights[at] = (at % columns === 0 ? 0 : this.heights[at - 1]!) + terrain[at]!;
    this.rows = terrain.length / columns;
    const pieces = new Map(stage.pieces.map((it, at) => [at, pieceOf(it)]));
    this.place = { west, north, pieces, links: stage.links, exits: [], terrain: { columns, rows: this.rows, heights: this.heights } };
    this.relief = new Relief(pieces, stage.links, heightsOf(this.place));
    this.boxes = Array.from({ length: stage.boxes.length / BOX.length }, (_, at) => boxOf(stage.boxes.slice(at * BOX.length, (at + 1) * BOX.length)));
    for (const box of this.boxes) {
      const reach = (i: 0 | 1) => box.axes.reduce((sum, axis, at) => sum + Math.abs(axis[i]) * box.half[at]!, 0);
      const squares = (i: 0 | 1) => [Math.floor((box.at[i] - reach(i)) / SQUARE), Math.floor((box.at[i] + reach(i)) / SQUARE)] as const;
      const [[left, right], [low, high]] = [squares(0), squares(1)];
      for (let x = left; x <= right; x++) {
        for (let y = low; y <= high; y++) {
          const there = this.squares.get(`${x} ${y}`);
          if (there) there.push(box);
          else this.squares.set(`${x} ${y}`, [box]);
        }
      }
    }
  }

  get east() {
    return this.west + (this.columns - 1) * STEP;
  }
  get south() {
    return this.north - (this.rows - 1) * STEP;
  }

  /** Of the land alone. */
  terrainAt = (x: number, y: number) => heightAt(this.place, x, y);

  /** Where somebody stands. The game does not tell how high bridges and stairs are, but mostly they are one of the boxes. */
  heightAt(x: number, y: number, plane: number): number {
    const land = this.terrainAt(x, y);
    if (plane === 0) return land;
    const wanted = this.relief.heightAt(x, y, plane) ?? land;
    let [best, away] = [wanted, NEAR];
    for (const box of this.squares.get(`${Math.floor(x / SQUARE)} ${Math.floor(y / SQUARE)}`) ?? []) {
      const top = topOf(box, x, y);
      if (top === null || Math.abs(top - wanted) >= away) continue;
      [best, away] = [top, Math.abs(top - wanted)];
    }
    return best;
  }

  /** A picture from above, 255 where one can walk on the land. The first row is the northern one. */
  walkable(): { width: number; height: number; cells: Uint8Array } {
    const [width, height] = [Math.ceil(((this.columns - 1) * STEP) / CELL), Math.ceil(((this.rows - 1) * STEP) / CELL)];
    const cells = new Uint8Array(width * height);
    for (const p of this.place.pieces.values()) {
      if (p.plane !== 0 || p.top <= p.bottom) continue;
      const from = Math.max(0, Math.ceil((this.north - p.top) / CELL - 0.5));
      for (let row = from; row < height; row++) {
        const y = this.north - (row + 0.5) * CELL;
        if (y < p.bottom) break;
        const up = (y - p.bottom) / (p.top - p.bottom);
        const left = p.bottomLeft + (p.topLeft - p.bottomLeft) * up;
        const right = p.bottomRight + (p.topRight - p.bottomRight) * up;
        const first = Math.max(0, Math.ceil((left - this.west) / CELL - 0.5));
        const last = Math.min(width, Math.ceil((right - this.west) / CELL - 0.5));
        if (last > first) cells.fill(255, row * width + first, row * width + last);
      }
    }
    return { width, height, cells };
  }

  /** The ground of bridges, stairs and the like, without that under doors: three numbers for each corner of a triangle. */
  bridges(doors: ReadonlySet<number>): Float32Array {
    const corners: number[] = [];
    for (const p of this.place.pieces.values()) {
      if (p.plane === 0 || p.top <= p.bottom || doors.has(p.plane)) continue;
      const rows = Math.min(60, Math.ceil((p.top - p.bottom) / 90));
      const columns = Math.min(60, Math.ceil(Math.max(p.topRight - p.topLeft, p.bottomRight - p.bottomLeft, 1) / 90));
      const at = (row: number, column: number): Triple => {
        const down = row / rows;
        const left = p.topLeft + (p.bottomLeft - p.topLeft) * down;
        const right = p.topRight + (p.bottomRight - p.topRight) * down;
        const [x, y] = [left + ((right - left) * column) / columns, p.top + (p.bottom - p.top) * down];
        return [x, y, this.heightAt(x, y, p.plane) + 2];
      };
      for (let row = 0; row < rows; row++) {
        for (let column = 0; column < columns; column++) {
          const [a, b, c, d] = [at(row, column), at(row, column + 1), at(row + 1, column), at(row + 1, column + 1)];
          // A step between two boxes is no slope
          const all = [a[2], b[2], c[2], d[2]];
          if (Math.max(...all) - Math.min(...all) > 120) continue;
          corners.push(...a, ...c, ...b, ...b, ...c, ...d);
        }
      }
    }
    return new Float32Array(corners);
  }

  /** The wall of the door on this plane. `null` if the map has no such plane. */
  gate(plane: number): Gate | null {
    const own = [...this.place.pieces.values()].filter((it) => it.plane === plane);
    const points = own.flatMap((p) => [[p.topLeft, p.top], [p.topRight, p.top], [p.bottomLeft, p.bottom], [p.bottomRight, p.bottom]] as [number, number][]);
    if (points.length === 0) return null;
    // The smallest rectangle around it. Its longer side goes across the way
    let best = { area: Infinity, x: 0, y: 0, angle: 0, length: 0 };
    for (let step = 0; step < 90; step++) {
      const angle = (step * Math.PI) / 180;
      const [c, s] = [Math.cos(angle), Math.sin(angle)];
      const along = points.map(([x, y]) => x * c + y * s);
      const across = points.map(([x, y]) => y * c - x * s);
      const [a1, a2, b1, b2] = [Math.min(...along), Math.max(...along), Math.min(...across), Math.max(...across)];
      const area = (a2 - a1) * (b2 - b1);
      if (area >= best.area) continue;
      const [u, v] = [(a1 + a2) / 2, (b1 + b2) / 2];
      const isAlong = a2 - a1 >= b2 - b1;
      best = { area, x: u * c - v * s, y: u * s + v * c, angle: isAlong ? angle : angle + Math.PI / 2, length: Math.max(a2 - a1, b2 - b1) };
    }
    return { plane, at: [best.x, best.y, this.heightAt(best.x, best.y, plane)], angle: best.angle, length: best.length };
  }
}

/** The party can go over several maps. Each of them has its own land, for its time. */
export interface Stay {
  from: number;
  land: Land;
}
export const stayAt = (stays: readonly Stay[], now: number): Stay => stays.findLast((it) => it.from <= now) ?? stays[0]!;
