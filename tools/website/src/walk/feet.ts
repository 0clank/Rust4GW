// Walking on the ground of a map: from piece to piece where the game links them, along walls, and the shortest way to a place.

import type { Land } from "../cinema/land";
import { shared, sides, type Line, type Piece } from "../map-viewer/ground";
import { neighbours, size } from "../map-viewer/portal";
import type { Point } from "../site/board";

/** Where somebody stands: the piece of the ground belongs to it, because one can stand on a bridge or below it. */
export interface Spot {
  x: number;
  y: number;
  z: number;
  piece: number;
}

/** What is smaller, compared to the largest part, are only crumbs of the ground. */
const CRUMB = 0.005;
/** Longer steps could go over a thin wall. */
const STEP = 12;
/** Corners are rounded to whole numbers, so there are gaps between two pieces, larger ones where a bridge begins. */
const GAP = 8;
/** At a corner, a step can go over so many pieces. */
const OVER = 3;
/** So far to the side somebody turns who runs into a wall, in degrees. */
const ALONG = [12, 25, 38, 51, 64, 76];
/** The way to a place keeps so far from the ends of the side between two pieces. */
const OFF = 20;

const between = (it: number, least: number, most: number) => Math.min(Math.max(least, most), Math.max(Math.min(least, most), it));

/** How far a point is beside a piece, and 0 on it. */
function beside(p: Piece, x: number, y: number): number {
  const [nearX, nearY] = nearestOn(p, x, y);
  return Math.hypot(x - nearX, y - nearY);
}

/** The nearest point of a piece. Some are long and thin and lie across, so that only their sides tell how near they are. */
function nearestOn(p: Piece, x: number, y: number): Point {
  if (y >= p.bottom && y <= p.top && p.top > p.bottom) {
    const up = (y - p.bottom) / (p.top - p.bottom);
    if (x >= p.bottomLeft + (p.topLeft - p.bottomLeft) * up && x <= p.bottomRight + (p.topRight - p.bottomRight) * up) return [x, y];
  }
  let [best, away]: [Point, number] = [[p.topLeft, p.top], Infinity];
  for (const { x1, y1, x2, y2 } of sides(p)) {
    const [dx, dy] = [x2 - x1, y2 - y1];
    const at = between(((x - x1) * dx + (y - y1) * dy) / Math.max(1e-9, dx * dx + dy * dy), 0, 1);
    const [nearX, nearY] = [x1 + dx * at, y1 + dy * at];
    const own = Math.hypot(x - nearX, y - nearY);
    if (own < away) [best, away] = [[nearX, nearY], own];
  }
  return best;
}

export class Feet {
  private readonly pieces = new Map<number, Piece>();
  private readonly next: ReadonlyMap<number, readonly number[]>;
  /** Pieces between which one can walk have the same number. */
  private readonly parts = new Map<number, number>();
  /** The parts on which somebody can be. */
  private readonly own: ReadonlySet<number>;
  private readonly doors = new Map<string, Line | null>();

  /** `isInside` tells whether a point belongs to the map: the ground goes on behind the exits, but nobody comes there. */
  constructor(
    readonly land: Land,
    private readonly isInside: (x: number, y: number) => boolean = () => true,
  ) {
    for (const it of land.places()) this.pieces.set(it, land.piece(it));
    this.next = neighbours(land.links);
    /** How much of each part is inside. */
    const sizes: number[] = [];
    for (const place of this.pieces.keys()) {
      if (this.parts.has(place)) continue;
      const part = sizes.length;
      let inside = 0;
      const open = [place];
      this.parts.set(place, part);
      for (let now = open.pop(); now !== undefined; now = open.pop()) {
        const p = this.pieces.get(now)!;
        if (isInside((p.topLeft + p.topRight + p.bottomLeft + p.bottomRight) / 4, (p.top + p.bottom) / 2)) inside += size(p);
        for (const it of this.next.get(now) ?? []) {
          if (this.parts.has(it)) continue;
          this.parts.set(it, part);
          open.push(it);
        }
      }
      sizes.push(inside);
    }
    const most = Math.max(...sizes);
    this.own = new Set(sizes.flatMap((it, part) => (it > 0 && it >= most * CRUMB ? [part] : [])));
  }

  partOf = ({ piece }: Spot): number => this.parts.get(piece)!;
  planeOf = ({ piece }: Spot): number => this.pieces.get(piece)!.plane;

  /** The nearest place to stand, `within` so many units. Of two on top of each other the one nearest to the height `z`. */
  nearest(x: number, y: number, { z, parts = this.own, within = Infinity }: { z?: number | undefined; parts?: ReadonlySet<number>; within?: number } = {}): Spot | null {
    let best: { piece: number; at: Point; away: number } | null = null;
    for (const [piece, p] of this.pieces) {
      if (!parts.has(this.parts.get(piece)!)) continue;
      // Most of them are far away
      if (best && best.away > 0 && (y < p.bottom - best.away || y > p.top + best.away)) continue;
      const at = nearestOn(p, x, y);
      let away = Math.hypot(at[0] - x, at[1] - y);
      if (away > within) continue;
      if (z !== undefined && away < 1) away = Math.abs(this.land.heightAt(at[0], at[1], p.plane) - z) / 1_000;
      if ((!best || away < best.away) && this.isInside(...at)) best = { piece, at, away };
    }
    if (!best) return null;
    const { piece, at: [ownX, ownY] } = best;
    return { x: ownX, y: ownY, z: this.land.heightAt(ownX, ownY, this.pieces.get(piece)!.plane, z), piece };
  }

  /** The piece on which somebody is after a step to a point, or nothing if there is a wall. */
  private under(from: number, x: number, y: number): number | null {
    if (beside(this.pieces.get(from)!, x, y) < 1) return from;
    let near = [from];
    const seen = new Set(near);
    let beyond: number | null = beside(this.pieces.get(from)!, x, y) <= GAP ? from : null;
    for (let step = 0; step < OVER && near.length > 0; step++) {
      const all: number[] = [];
      for (const it of near) {
        for (const other of this.next.get(it) ?? []) {
          if (seen.has(other)) continue;
          seen.add(other);
          const away = beside(this.pieces.get(other)!, x, y);
          if (away < 1) return other;
          if (away > STEP + GAP) continue;
          if (away <= GAP) beyond ??= other;
          all.push(other);
        }
      }
      near = all;
    }
    return beyond;
  }

  private put(from: Spot, x: number, y: number): Spot | null {
    const piece = this.isInside(x, y) ? this.under(from.piece, x, y) : null;
    return piece === null ? null : { x, y, z: this.land.heightAt(x, y, this.pieces.get(piece)!.plane, from.z), piece };
  }

  /** So far in one direction. At a wall it goes on along it, and slower. */
  step(from: Spot, east: number, north: number): Spot {
    const count = Math.max(1, Math.ceil(Math.hypot(east, north) / STEP));
    let now = from;
    for (let step = 0; step < count; step++) {
      const [x, y] = [east / count, north / count];
      let next = this.put(now, now.x + x, now.y + y);
      for (const degrees of ALONG) {
        if (next) break;
        const [c, s] = [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
        next = this.put(now, now.x + (x * c - y * s) * c, now.y + (y * c + x * s) * c) ?? this.put(now, now.x + (x * c + y * s) * c, now.y + (y * c - x * s) * c);
      }
      if (!next) break;
      now = next;
    }
    return now;
  }

  /** Where one is after going straight to a point, or nothing if there is a wall before it. */
  straight(from: Spot, x: number, y: number): Spot | null {
    const count = Math.ceil(Math.hypot(x - from.x, y - from.y) / STEP);
    let now: Spot | null = from;
    for (let step = 1; step <= count && now; step++) now = this.put(now, from.x + ((x - from.x) * step) / count, from.y + ((y - from.y) * step) / count);
    return now;
  }

  private isStraight(from: Spot, to: Spot): boolean {
    const end = this.straight(from, to.x, to.y);
    return end !== null && this.planeOf(end) === this.planeOf(to);
  }

  /** The side through which one goes from one piece to another. */
  private door(one: number, other: number): Line | null {
    const key = `${one} ${other}`;
    let door = this.doors.get(key);
    if (door !== undefined) return door;
    door = null;
    for (const a of sides(this.pieces.get(one)!)) {
      for (const b of sides(this.pieces.get(other)!)) {
        const part = shared(a, b);
        if (!part) continue;
        const at = (t: number): Point => [a.x1 + (a.x2 - a.x1) * t, a.y1 + (a.y2 - a.y1) * t];
        const [[x1, y1], [x2, y2]] = [at(part[0]), at(part[1])];
        if (!door || Math.hypot(x2 - x1, y2 - y1) > Math.hypot(door.x2 - door.x1, door.y2 - door.y1)) door = { plane: a.plane, x1, y1, x2, y2 };
      }
    }
    this.doors.set(key, door);
    return door;
  }

  /** The way to a place, without the first spot. Nothing if none leads there. */
  wayTo(from: Spot, to: Spot): Spot[] | null {
    if (this.partOf(from) !== this.partOf(to)) return null;
    if (this.isStraight(from, to)) return [to];
    interface Reached { spot: Spot; before: Reached | null; walked: number; all: number }
    const best = new Map<number, number>([[from.piece, 0]]);
    const open: Reached[] = [{ spot: from, before: null, walked: 0, all: 0 }];
    const done = new Set<number>();
    let end: Reached | null = null;
    while (open.length > 0 && !end) {
      const now = pop(open);
      const { spot, walked } = now;
      if (done.has(spot.piece)) continue;
      done.add(spot.piece);
      if (spot.piece === to.piece) end = now;
      for (const piece of this.next.get(spot.piece) ?? []) {
        if (done.has(piece)) continue;
        const door = this.door(spot.piece, piece);
        if (!door) continue;
        const [x, y] = through(door, spot, to);
        if (!this.isInside(x, y)) continue;
        const far = walked + Math.hypot(x - spot.x, y - spot.y);
        if (far >= (best.get(piece) ?? Infinity)) continue;
        best.set(piece, far);
        push(open, { spot: { x, y, z: 0, piece }, before: now, walked: far, all: far + Math.hypot(to.x - x, to.y - y) });
      }
    }
    if (!end) return null;
    const way: Spot[] = [to];
    for (let it: Reached | null = end; it; it = it.before) way.unshift(it.spot);
    for (const [at, it] of way.entries()) if (at > 0) it.z = this.land.heightAt(it.x, it.y, this.pieces.get(it.piece)!.plane, way[at - 1]!.z);
    return this.straightened(way);
  }

  /** Without the points that one can leave out. */
  private straightened(way: readonly Spot[]): Spot[] {
    const short: Spot[] = [];
    for (let at = 0; at < way.length - 1; ) {
      let next = at + 1;
      // A few points later it can be straight again
      for (let far = at + 2, missed = 0; far < way.length && missed < 4; far++) {
        if (this.isStraight(way[at]!, way[far]!)) [next, missed] = [far, 0];
        else missed += 1;
      }
      short.push(way[next]!);
      at = next;
    }
    return short;
  }
}

/** Where the straight line to the aim goes through a door, or else the end of the door that is nearer to it. */
function through({ x1, y1, x2, y2 }: Line, from: Spot, to: Spot): Point {
  const [dx, dy, toX, toY] = [x2 - x1, y2 - y1, to.x - from.x, to.y - from.y];
  const long = Math.hypot(dx, dy);
  const cross = toX * dy - toY * dx;
  const middle = Math.abs(cross) < 1e-6 ? 0.5 : (toX * (from.y - y1) - toY * (from.x - x1)) / -cross;
  const off = Math.min(0.5, OFF / Math.max(1, long));
  const at = between(middle, off, 1 - off);
  return [x1 + dx * at, y1 + dy * at];
}

// The nearest one is always the first, and each one is before those at twice its place
function push<T extends { all: number }>(heap: T[], it: T) {
  heap.push(it);
  for (let at = heap.length - 1; at > 0; ) {
    const up = (at - 1) >> 1;
    if (heap[up]!.all <= heap[at]!.all) break;
    [heap[up], heap[at]] = [heap[at]!, heap[up]!];
    at = up;
  }
}
function pop<T extends { all: number }>(heap: T[]): T {
  const first = heap[0]!;
  const last = heap.pop()!;
  if (heap.length > 0) {
    heap[0] = last;
    for (let at = 0; ; ) {
      let least = at;
      for (const under of [2 * at + 1, 2 * at + 2]) if (under < heap.length && heap[under]!.all < heap[least]!.all) least = under;
      if (least === at) break;
      [heap[at], heap[least]] = [heap[least]!, heap[at]!];
      at = least;
    }
  }
  return first;
}
