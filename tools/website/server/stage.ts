// The land of a map with all that stands on it, for everybody who draws it in 3D: src/cinema, src/walk. It is made of the same files as
// the simulation reads, and has no model and no picture of the game in it, only heights and boxes. The browser works out the rest.

import { join } from "node:path";
import { DatabaseSync, type SQLOutputValue } from "node:sqlite";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import { BOX, type Stage } from "../src/cinema/film.ts";
import { unpack } from "../src/map-viewer/landscape.ts";
import { asPacked, type Packed } from "./browser.ts";

/** So many are kept in the memory of the server, of about 0.2 MB each. */
const MOST_KEPT = 40;

const pack = promisify(gzip);

type Row = Record<string, SQLOutputValue>;

/** Reads only what is asked for, so the memory of the server stays small. It is closed again, because `git pull` cannot replace an open
 *  file on Windows. */
function rowsOf(home: string, name: string, sql: string, value: number): Row[] {
  const db = new DatabaseSync(join(home, "world", name), { readOnly: true });
  try {
    return db.prepare(sql).all(value);
  } finally {
    db.close();
  }
}

/** Missions have the number of their outpost, and some of them another ground. `ofOutpost` asks for that of the outpost then. */
function landOf(home: string, map: number, ofOutpost: boolean): Row | undefined {
  const by = (table: string) => rowsOf(home, "ground.db", `SELECT * FROM landscape WHERE file = (SELECT landscape FROM ${table} WHERE map = ?)`, map)[0];
  const apart = by("mission_ground");
  if (ofOutpost) return apart && by("map_place");
  return apart ?? by("map_place");
}

/** `null` if nobody knows the ground of the map, or if the outpost has the same one as the map. */
export async function readStage(home: string, map: number, ofOutpost = false): Promise<Stage | null> {
  const found = landOf(home, map, ofOutpost);
  if (!found) return null;
  const [west, north, columns] = [Number(found.west), Number(found.north), Number(found.columns)];
  const land = await unpack({ west, north, columns, ground: found.ground as Uint8Array, terrain: found.terrain as Uint8Array });
  const boxes = rowsOf(
    home,
    "props.db",
    `SELECT position_x AS x, position_y AS y, position_height AS z, scale_length AS length, scale_width AS width, scale_height AS height,
       rotation_yaw AS yaw, rotation_pitch AS pitch, rotation_roll AS roll FROM props WHERE landscape = ? ORDER BY box`,
    Number(found.file),
  ).flatMap((it) => BOX.map((name) => Number(it[name])));
  const [region] = rowsOf(home, "world.db", "SELECT r.name FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region WHERE m.id = ? ORDER BY a.id LIMIT 1", map);
  const { heights } = land.terrain;
  return {
    map,
    region: region?.name ? String(region.name) : null,
    west,
    north,
    columns,
    terrain: Array.from(heights, (it, at) => (at % columns === 0 ? it : it - heights[at - 1]!)),
    pieces: Array.from(land.pieces.values(), (it) => [it.plane, it.top, it.topLeft, it.topRight, it.bottom, it.bottomLeft, it.bottomRight]),
    links: land.links,
    boxes,
  };
}

/**
 * The packed files by their names: the number of the map, or `outpost-214` for the outpost of a mission that has another ground.
 * Those that were asked for last are kept: the databases are only changed together with the server.
 */
export function stagesIn(home: string): (name: string) => Promise<Packed | null> {
  const kept = new Map<string, Promise<Packed | null>>();
  return async (name) => {
    const [, outpost, map] = /^(outpost-)?(\d{1,6})$/.exec(name) ?? [];
    if (!map) return null;
    const known = kept.get(name);
    kept.delete(name);
    const file = known ?? readStage(home, Number(map), outpost !== undefined).then(async (it) => it && asPacked("application/json", await pack(JSON.stringify(it))));
    kept.set(name, file);
    // What does not exist takes no room
    file.then((it) => it ?? kept.delete(name), () => kept.delete(name));
    for (const old of [...kept.keys()].slice(0, Math.max(0, kept.size - MOST_KEPT))) kept.delete(old);
    return file;
  };
}
