// The land of a whole continent in 3D, put together from that of all its maps. It is made with the other files of the pages: prepared.ts.

import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { Stage } from "../src/cinema/film.ts";
import { areaOf, CONTINENTS, type Area, type Placed } from "../src/map-viewer/continent.ts";
import { heightAt, STEP, unpack } from "../src/map-viewer/landscape.ts";

/** About so many heights are in a file, so that a phone can draw them. */
const MOST = 160_000;
/** Hills are so many times as high as they are: a continent is a hundred times as wide as its highest mountain is high. */
const HIGHER = 4;
/** Where nobody can walk, the maps end anywhere. So many steps from the ground on which one can walk a height counts half. */
const NEAR = 3;
/** The region whose colors a map has when the database does not know its own. */
const LOOKS: Record<string, string> = { tyria: "Kryta", elona: "Kourna", torment: "Realm of Torment", mists: "The Battle Isles" };
/** How often the land between two maps is evened out. */
const SMOOTHED = 40;

/** Heights on a grid, and how sure each of them is. */
interface Grid {
  columns: number;
  rows: number;
  sums: Float64Array;
  weights: Float64Array;
}

/** Steps to the nearest marked cell, along the rows and the columns. */
export function stepsTo(marked: Uint8Array, columns: number): Uint16Array {
  const far = Uint16Array.from(marked, (it) => (it ? 0 : 60_000));
  const rows = marked.length / columns;
  const look = (at: number, from: number, isThere: boolean) => {
    if (isThere && far[from]! + 1 < far[at]!) far[at] = far[from]! + 1;
  };
  for (let row = 0, at = 0; row < rows; row++) for (let column = 0; column < columns; column++, at++) (look(at, at - 1, column > 0), look(at, at - columns, row > 0));
  for (let row = rows - 1, at = far.length - 1; row >= 0; row--) for (let column = columns - 1; column >= 0; column--, at--) (look(at, at + 1, column < columns - 1), look(at, at + columns, row < rows - 1));
  return far;
}

/** Heights for the places without one, from those around them, so that nothing ends in a cliff. */
export function filled({ columns, rows, sums, weights }: Grid): Float64Array {
  const heights = Float64Array.from(sums, (it, at) => (weights[at]! > 0 ? it / weights[at]! : NaN));
  const mean = (at: number, all: Float64Array) => {
    const [column, row] = [at % columns, Math.floor(at / columns)];
    let [sum, count] = [0, 0];
    for (const [isThere, from] of [[column > 0, at - 1], [column < columns - 1, at + 1], [row > 0, at - columns], [row < rows - 1, at + columns]] as const) {
      if (!isThere || Number.isNaN(all[from]!)) continue;
      sum += all[from]!;
      count++;
    }
    return count === 0 ? NaN : sum / count;
  };
  const open = Array.from(heights.keys()).filter((at) => Number.isNaN(heights[at]!));
  if (open.length === heights.length) return heights.fill(0);
  // From the edges of the maps on
  for (let left = open; left.length > 0; ) {
    const found = left.map((at) => mean(at, heights));
    left.forEach((at, i) => (heights[at] = found[i]!));
    left = left.filter((at) => Number.isNaN(heights[at]!));
  }
  for (let round = 0; round < SMOOTHED; round++) for (const at of open) heights[at] = mean(at, heights);
  return heights;
}

export async function continentLand(home: string, key: string): Promise<Stage | null> {
  const number = CONTINENTS.find((it) => it.key === key)?.number;
  if (number === undefined) return null;
  const [ground, world] = ["ground.db", "world.db"].map((it) => new DatabaseSync(join(home, "world", it), { readOnly: true })) as [DatabaseSync, DatabaseSync];
  try {
    const places = ground.prepare("SELECT * FROM map_place WHERE continent = ? ORDER BY map").all(number);
    if (places.length === 0) return null;
    const areas = [...Map.groupBy(places, (it) => Number(it.landscape))].map(([file, all]) => ({ area: areaOf(file, [], all[0] as unknown as Placed), maps: all.map((it) => Number(it.map)) }));
    const edges = (of: (area: Area) => number, more: (...all: number[]) => number) => more(...areas.map((it) => of(it.area)));
    const west = edges((it) => it.x - it.width / 2, Math.min);
    const east = edges((it) => it.x + it.width / 2, Math.max);
    const south = edges((it) => it.y - it.height / 2, Math.min);
    const north = edges((it) => it.y + it.height / 2, Math.max);
    const step = STEP * Math.ceil(Math.sqrt(((east - west) * (north - south)) / MOST) / STEP);
    const [columns, rows] = [Math.ceil((east - west) / step) + 1, Math.ceil((north - south) / step) + 1];
    const grid: Grid = { columns, rows, sums: new Float64Array(columns * rows), weights: new Float64Array(columns * rows) };
    const read = ground.prepare("SELECT west, north, columns, ground, terrain FROM landscape WHERE file = ?");
    const regionOf = world.prepare("SELECT r.name FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region WHERE m.id = ? ORDER BY a.id LIMIT 1");
    const regions: NonNullable<Stage["regions"]> = [];
    for (const { area, maps } of areas) {
      const row = read.get(area.landscape);
      if (!row) continue;
      const land = await unpack({ west: Number(row.west), north: Number(row.north), columns: Number(row.columns), ground: row.ground as Uint8Array, terrain: row.terrain as Uint8Array });
      const [left, right] = [Math.ceil((area.x - area.width / 2 - west) / step), Math.floor((area.x + area.width / 2 - west) / step)];
      const [top, bottom] = [Math.ceil((north - area.y - area.height / 2) / step), Math.floor((north - area.y + area.height / 2) / step)];
      const [wide, high] = [right - left + 1, bottom - top + 1];
      const isWalked = new Uint8Array(wide * high);
      const cell = (x: number, most: number) => Math.min(most - 1, Math.max(0, Math.round(x)));
      for (const p of land.pieces.values()) {
        const [first, last] = [cell((Math.min(p.topLeft, p.bottomLeft) + area.east - west) / step - left, wide), cell((Math.max(p.topRight, p.bottomRight) + area.east - west) / step - left, wide)];
        for (let own = cell((north - p.top - area.north) / step - top, high); own <= cell((north - p.bottom - area.north) / step - top, high); own++) isWalked.fill(1, own * wide + first, own * wide + last + 1);
      }
      const far = stepsTo(isWalked, wide);
      for (let own = 0; own < high; own++) {
        for (let column = 0; column < wide; column++) {
          const [x, y] = [west + (left + column) * step - area.east, north - (top + own) * step - area.north];
          let sum = 0;
          for (const [i, j] of [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]] as const) sum += heightAt(land, x + i * step, y + j * step);
          const edge = Math.min(column, own, wide - 1 - column, high - 1 - own) + 1;
          const weight = Math.min(1, edge / 5) / (1 + (far[own * wide + column]! / NEAR) ** 4);
          const at = (top + own) * columns + left + column;
          grid.sums[at]! += (sum / 4) * weight;
          grid.weights[at]! += weight;
        }
      }
      const name = maps.map((it) => regionOf.get(it)?.name).find((it) => it);
      regions.push([name ? String(name) : null, area.x - area.width / 2, area.y - area.height / 2, area.x + area.width / 2, area.y + area.height / 2]);
    }
    const heights = filled(grid).map((it) => Math.max(-32_000, Math.min(32_000, Math.round(it * HIGHER))));
    return {
      map: 0,
      region: LOOKS[key] ?? null,
      regions,
      west,
      north,
      columns,
      step,
      terrain: Array.from(heights, (it, at) => (at % columns === 0 ? it : it - heights[at - 1]!)),
      pieces: [],
      links: [],
      boxes: [],
    };
  } finally {
    ground.close();
    world.close();
  }
}
