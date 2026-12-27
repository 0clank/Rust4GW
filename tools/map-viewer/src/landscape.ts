// Unpacks the ground of a map from ground.db, as crates/gw-record/src/landscape/ground.sql describes it.

import type { Piece } from "./ground";
import type { Heights } from "./relief";

/** Between two heights, in units of the game. */
export const STEP = 192;

export interface Landscape {
  west: number;
  north: number;
  pieces: Map<number, Piece>;
  links: [number, number][];
  exits: { x: number; y: number }[];
  terrain: Terrain;
}

/** Heights in rows from north to south, each from west to east. */
export interface Terrain {
  columns: number;
  rows: number;
  heights: Int16Array;
}

export interface Packed {
  west: number;
  north: number;
  columns: number;
  ground: Uint8Array;
  terrain: Uint8Array;
}

async function unzip(bytes: Uint8Array): Promise<DataView> {
  const stream = new Blob([bytes as Uint8Array<ArrayBuffer>]).stream().pipeThrough(new DecompressionStream("deflate"));
  return new DataView(await new Response(stream).arrayBuffer());
}

export async function unpackTerrain(packed: Uint8Array, columns: number): Promise<Terrain> {
  const numbers = await unzip(packed);
  const heights = new Int16Array(numbers.byteLength / 2);
  for (let i = 0; i < heights.length; i++) heights[i] = (i % columns === 0 ? 0 : heights[i - 1]!) + numbers.getInt16(i * 2, true);
  return { columns, rows: heights.length / columns, heights };
}

export async function unpack({ west, north, columns, ground, terrain }: Packed): Promise<Landscape> {
  const [numbers, heights] = await Promise.all([unzip(ground), unpackTerrain(terrain, columns)]);
  let at = 0;
  const take = (count: number) => {
    const list = new Int32Array(count);
    let last = 0;
    for (let i = 0; i < count; i++, at += 4) list[i] = last += numbers.getInt32(at, true);
    return list;
  };
  const [pieceCount, linkCount, exitCount] = [take(1)[0]!, take(1)[0]!, take(1)[0]!];
  const [plane, top, topLeft, topRight, bottom, bottomLeft, bottomRight] = Array.from({ length: 7 }, () => take(pieceCount)) as [
    Int32Array, Int32Array, Int32Array, Int32Array, Int32Array, Int32Array, Int32Array,
  ];
  const [one, other, x, y] = [take(linkCount), take(linkCount), take(exitCount), take(exitCount)];
  return {
    west,
    north,
    pieces: new Map(Array.from(plane, (level, i) => [i, {
      plane: level, top: top[i]!, topLeft: topLeft[i]!, topRight: topRight[i]!,
      bottom: bottom[i]!, bottomLeft: bottomLeft[i]!, bottomRight: bottomRight[i]!,
    }])),
    links: Array.from(one, (first, i) => [first, other[i]!]),
    exits: Array.from(x, (east, i) => ({ x: east, y: y[i]! })),
    terrain: heights,
  };
}

/** How high the terrain is at a point. Outside of it, that at its edge. */
export function heightAt({ west, north, terrain: { columns, rows, heights } }: Landscape, x: number, y: number): number {
  const right = Math.min(columns - 1, Math.max(0, (x - west) / STEP));
  const down = Math.min(rows - 1, Math.max(0, (north - y) / STEP));
  const [column, row] = [Math.min(columns - 2, Math.floor(right)), Math.min(rows - 2, Math.floor(down))];
  const height = (i: number, j: number) => heights[(row + i) * columns + column + j]!;
  const upper = height(0, 0) + (height(0, 1) - height(0, 0)) * (right - column);
  const lower = height(1, 0) + (height(1, 1) - height(1, 0)) * (right - column);
  return upper + (lower - upper) * (down - row);
}

/** The heights of the pieces that lie on the terrain. Bridges and stairs are models on it, whose heights are not in the file. */
export function heightsOf(land: Landscape): Map<number, Heights> {
  const found = new Map<number, Heights>();
  for (const [place, p] of land.pieces) {
    if (p.plane !== 0) continue;
    const rows = Math.ceil((p.top - p.bottom) / STEP) + 1;
    const columns = Math.ceil(Math.max(p.topRight - p.topLeft, p.bottomRight - p.bottomLeft) / STEP) + 1;
    if (rows < 2 || columns < 2) continue;
    const all: number[] = [];
    for (let row = 0; row < rows; row++) {
      const down = row / (rows - 1);
      const left = p.topLeft + (p.bottomLeft - p.topLeft) * down;
      const right = p.topRight + (p.bottomRight - p.topRight) * down;
      const y = p.top + (p.bottom - p.top) * down;
      for (let column = 0; column < columns; column++) all.push(heightAt(land, left + ((right - left) * column) / (columns - 1), y));
    }
    found.set(place, { columns, all });
  }
  return found;
}
