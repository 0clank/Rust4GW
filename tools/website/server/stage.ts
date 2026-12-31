// The land of a map with all that stands on it, for the films: src/cinema. It is made of the same files as the simulation reads, and
// has no model and no picture of the game in it, only heights and boxes.

import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import initSqlJs, { type Database, type SqlValue } from "sql.js";
import type { Stage } from "../src/cinema/film.ts";
import { unpack } from "../src/map-viewer/landscape.ts";
import { asPacked, type Packed } from "./browser.ts";

/** So many are kept in the memory of the server. */
const MOST_KEPT = 6;

const pack = promisify(gzip);

async function using<T>(home: string, name: string, use: (rows: (sql: string, of: number) => SqlValue[][]) => T): Promise<T> {
  const sql = await initSqlJs({ locateFile: () => createRequire(import.meta.url).resolve("sql.js/dist/sql-wasm.wasm") });
  const db: Database = new sql.Database(await readFile(join(home, "world", name)));
  try {
    return use((text, of) => db.exec(text, [of])[0]?.values ?? []);
  } finally {
    db.close();
  }
}

/** `null` if nobody knows the ground of the map. */
export async function readStage(home: string, map: number): Promise<Stage | null> {
  // Missions have the number of their outpost, and some of them another ground
  const found = await using(home, "ground.db", (rows) => {
    const [place] = [...rows("SELECT landscape FROM mission_ground WHERE map = ?", map), ...rows("SELECT landscape FROM map_place WHERE map = ?", map)];
    if (!place) return null;
    const [land] = rows("SELECT file, west, north, columns, ground, terrain FROM landscape WHERE file = ?", Number(place[0]));
    return land ?? null;
  });
  if (!found) return null;
  const [file, west, north, columns] = found.map(Number) as [number, number, number, number];
  const land = await unpack({ west, north, columns, ground: found[4] as Uint8Array, terrain: found[5] as Uint8Array });
  const boxes = await using(home, "props.db", (rows) =>
    rows(
      `SELECT position_x, position_y, position_height, scale_length, scale_width, scale_height, rotation_yaw, rotation_pitch, rotation_roll
       FROM props WHERE landscape = ? ORDER BY box`,
      file,
    ).flatMap((it) => it.map(Number)),
  );
  const region = await using(home, "world.db", (rows) =>
    rows("SELECT r.name FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region WHERE m.id = ? ORDER BY a.id LIMIT 1", map),
  );
  const { heights } = land.terrain;
  return {
    map,
    region: region[0]?.[0] ? String(region[0][0]) : null,
    west,
    north,
    columns,
    terrain: Array.from(heights, (it, at) => (at % columns === 0 ? it : it - heights[at - 1]!)),
    pieces: Array.from(land.pieces.values(), (it) => [it.plane, it.top, it.topLeft, it.topRight, it.bottom, it.bottomLeft, it.bottomRight]),
    links: land.links,
    boxes,
  };
}

/** The packed files. Those that were asked for last are kept: the databases are only changed together with the server. */
export function stagesIn(home: string): (map: number) => Promise<Packed | null> {
  const kept = new Map<number, Promise<Packed | null>>();
  return (map) => {
    const known = kept.get(map);
    kept.delete(map);
    const file = known ?? readStage(home, map).then(async (it) => it && asPacked("application/json", await pack(JSON.stringify(it))));
    kept.set(map, file);
    file.catch(() => kept.delete(map));
    for (const old of [...kept.keys()].slice(0, Math.max(0, kept.size - MOST_KEPT))) kept.delete(old);
    return file;
  };
}
