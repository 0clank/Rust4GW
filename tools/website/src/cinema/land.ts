// The land of a map in 3D: how high it is, what stands on it, and where one can walk. All of it is worked out once from the file of the
// server: server/stage.ts

import type { Piece } from "../map-viewer/ground";
import { heightAt, STEP, type Landscape } from "../map-viewer/landscape";
import { boxOf, meets, type Box, type Triple } from "./box";
import { Decks, LEDGE } from "./decks";
import { BOX, type Stage } from "./film";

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
const squareAt = (x: number, y: number) => x * 100_000 + y;
const NONE: readonly Box[] = [];
/** Units of a picture that tells where one can walk. */
const CELL = 48;
/** The ground of a bridge is drawn in parts of up to 90 units, and in smaller ones where one of them goes up by more than `EVEN`. */
const EVEN = 40;
const FINEST = 1 / 4;
/** Pieces of the ground are looked up by squares of this size. */
const PIECES = 500;

/** Corners are rounded to whole numbers, so one can stand a little beside. */
function isOn(p: Piece, x: number, y: number): boolean {
  if (y < p.bottom || y > p.top || p.top === p.bottom) return false;
  const up = (y - p.bottom) / (p.top - p.bottom);
  return x >= p.bottomLeft + (p.topLeft - p.bottomLeft) * up - 1 && x <= p.bottomRight + (p.topRight - p.bottomRight) * up + 1;
}

const pieceOf = ([plane, top, topLeft, topRight, bottom, bottomLeft, bottomRight]: Stage["pieces"][number]): Piece => ({
  plane, top, topLeft, topRight, bottom, bottomLeft, bottomRight,
});

/** A path, or that of a map which lies somewhere on a continent. */
export type Within = string | { path: string; at: readonly [east: number, north: number] };

export class Land {
  readonly region: string | null;
  readonly west: number;
  readonly north: number;
  readonly columns: number;
  readonly rows: number;
  readonly heights: Int16Array;
  readonly boxes: Box[];
  /** Paths of an SVG, in the X and Y of the map: only the ground in them is shown as such on which one can walk. The rest is behind an exit. */
  within: readonly Within[] = [];
  /** Between two of its heights. */
  readonly step: number;
  readonly regions: NonNullable<Stage["regions"]>;
  private readonly place: Landscape;
  private decks: Decks | null = null;
  private readonly squares = new Map<number, Box[]>();
  /** The places of the pieces in each square, in rows from the south-west corner on. */
  private pieces: { columns: number; rows: number; all: number[][] } | null = null;

  constructor(stage: Stage) {
    const { west, north, columns, terrain } = stage;
    [this.region, this.west, this.north, this.columns] = [stage.region, west, north, columns];
    [this.step, this.regions] = [stage.step ?? STEP, stage.regions ?? []];
    this.heights = new Int16Array(terrain.length);
    for (let at = 0; at < terrain.length; at++) this.heights[at] = (at % columns === 0 ? 0 : this.heights[at - 1]!) + terrain[at]!;
    this.rows = terrain.length / columns;
    const pieces = new Map(stage.pieces.map((it, at) => [at, pieceOf(it)]));
    this.place = { west, north, pieces, links: stage.links, exits: [], terrain: { columns, rows: this.rows, heights: this.heights, step: this.step } };
    this.boxes = Array.from({ length: stage.boxes.length / BOX.length }, (_, at) => boxOf(stage.boxes.slice(at * BOX.length, (at + 1) * BOX.length)));
    for (const box of this.boxes) {
      const squares = (i: 0 | 1) => [Math.floor((box.at[i] - box.reach[i]) / SQUARE), Math.floor((box.at[i] + box.reach[i]) / SQUARE)] as const;
      const [[left, right], [low, high]] = [squares(0), squares(1)];
      for (let x = left; x <= right; x++) {
        for (let y = low; y <= high; y++) {
          const there = this.squares.get(squareAt(x, y));
          if (there) there.push(box);
          else this.squares.set(squareAt(x, y), [box]);
        }
      }
    }
  }

  get east() {
    return this.west + (this.columns - 1) * this.step;
  }
  get south() {
    return this.north - (this.rows - 1) * this.step;
  }

  /** Of the land alone. */
  terrainAt = (x: number, y: number) => heightAt(this.place, x, y);

  /** Where somebody stands. The game does not tell how high bridges and stairs are: `Decks`. */
  heightAt(x: number, y: number, plane: number): number {
    if (plane === 0) return this.terrainAt(x, y);
    this.decks ??= new Decks(this.place.pieces, this.place.links, this.terrainAt, this.boxesAt);
    return this.decks.heightAt(x, y, plane) ?? this.terrainAt(x, y);
  }

  private boxesAt = (x: number, y: number): readonly Box[] => this.squares.get(squareAt(Math.floor(x / SQUARE), Math.floor(y / SQUARE))) ?? NONE;

  /** The places of all pieces at a point, on any plane. */
  piecesAt(x: number, y: number): number[] {
    this.pieces ??= this.sorted();
    const { columns, rows, all } = this.pieces;
    const [column, row] = [Math.floor((x - this.west) / PIECES), Math.floor((y - this.south) / PIECES)];
    if (column < 0 || row < 0 || column >= columns || row >= rows) return [];
    return all[row * columns + column]!.filter((place) => isOn(this.place.pieces.get(place)!, x, y));
  }

  piece = (place: number): Piece => this.place.pieces.get(place)!;
  places = (): number[] => [...this.place.pieces.keys()];
  get links(): readonly [number, number][] {
    return this.place.links;
  }

  /**
   * How high something is at a point of a map from above, of which nobody has written down the plane: that of the bridge if there is only a
   * bridge, and of two on top of each other the one nearest to `before`, or else the upper one.
   */
  standAt(x: number, y: number, before?: number): number {
    const heights = this.planesAt(x, y).map((it) => this.heightAt(x, y, it));
    if (heights.length === 0) return this.terrainAt(x, y);
    return heights.reduce((a, b) => ((before === undefined ? b > a : Math.abs(b - before) < Math.abs(a - before)) ? b : a));
  }

  private planesAt = (x: number, y: number): number[] => [...new Set(this.piecesAt(x, y).map((it) => this.piece(it).plane))];

  /** How high all bridges, stairs and the like at a point are. */
  decksAt = (x: number, y: number): number[] => this.planesAt(x, y).flatMap((it) => (it === 0 ? [] : this.heightAt(x, y, it)));

  /** How much of a straight line is free until it meets a box, from 0 to 1. Boxes around its beginning do not count: an arch is one, too. */
  freeUntil(from: Triple, to: Triple): number {
    const way = to.map((it, i) => it - from[i]!) as Triple;
    const steps = Math.max(1, Math.ceil(Math.hypot(way[0], way[1]) / (SQUARE / 4)));
    const seen = new Set<Box>();
    let free = 1;
    for (let step = 0; step <= steps; step++) {
      if (step / steps > free + 1 / steps) break;
      const [x, y] = [from[0] + (way[0] * step) / steps, from[1] + (way[1] * step) / steps];
      for (const box of this.boxesAt(x, y)) {
        if (seen.has(box)) continue;
        seen.add(box);
        const met = meets(box, from, way);
        if (met !== null && met > 0) free = Math.min(free, met);
      }
    }
    return free;
  }

  /** Where a look from a point first meets the ground. `null` if it goes over the land. */
  seenFrom(eye: Triple, way: Triple, far: number): Triple | null {
    const at = (away: number): Triple => [eye[0] + way[0] * away, eye[1] + way[1] * away, eye[2] + way[2] * away];
    const isUnder = (away: number) => {
      const [x, y, z] = at(away);
      return z <= this.standAt(x, y);
    };
    let before = 0;
    for (let away = 0; away < far; ) {
      const [x, y, z] = at(away);
      if (x >= this.west && x <= this.east && y >= this.south && y <= this.north && isUnder(away)) {
        let [low, high] = [before, away];
        for (let step = 0; step < 12; step++) {
          const middle = (low + high) / 2;
          if (isUnder(middle)) high = middle;
          else low = middle;
        }
        return at(high);
      }
      before = away;
      // High over the ground it can take larger steps
      away += Math.max(30, (z - this.terrainAt(x, y)) * 0.25);
    }
    return null;
  }

  private sorted() {
    const [columns, rows] = [Math.ceil((this.east - this.west) / PIECES) + 1, Math.ceil((this.north - this.south) / PIECES) + 1];
    const all: number[][] = Array.from({ length: columns * rows }, () => []);
    const within = (at: number, most: number) => Math.min(most - 1, Math.max(0, Math.floor(at / PIECES)));
    for (const [place, p] of this.place.pieces) {
      const [left, right] = [within(Math.min(p.topLeft, p.bottomLeft) - 1 - this.west, columns), within(Math.max(p.topRight, p.bottomRight) + 1 - this.west, columns)];
      const [low, high] = [within(p.bottom - this.south, rows), within(p.top - this.south, rows)];
      for (let row = low; row <= high; row++) for (let column = left; column <= right; column++) all[row * columns + column]!.push(place);
    }
    return { columns, rows, all };
  }

  /** A picture from above, 255 where one can walk on the land. The first row is the northern one. */
  walkable(): { width: number; height: number; cells: Uint8Array } {
    const size = (CELL * this.step) / STEP;
    const [width, height] = [Math.ceil((this.east - this.west) / size), Math.ceil((this.north - this.south) / size)];
    const cells = new Uint8Array(width * height);
    // Of a continent only `within` tells it
    if (this.place.pieces.size === 0) cells.fill(255);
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
      const cover = (row: number, column: number, size: number) => {
        const [a, b, c, d] = [at(row, column), at(row, column + size), at(row + size, column), at(row + size, column + size)];
        const up = Math.max(a[2], b[2], c[2], d[2]) - Math.min(a[2], b[2], c[2], d[2]);
        // At the edge of a platform smaller ones come nearer to its wall, on which there are none
        if (size > FINEST && up > EVEN * size) {
          for (const [i, j] of [[0, 0], [0, 1], [1, 0], [1, 1]] as const) cover(row + (i * size) / 2, column + (j * size) / 2, size / 2);
        } else if (up <= LEDGE) corners.push(...a, ...c, ...b, ...b, ...c, ...d);
      };
      for (let row = 0; row < rows; row++) for (let column = 0; column < columns; column++) cover(row, column, 1);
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
