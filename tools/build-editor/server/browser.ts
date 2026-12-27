// What the browser needs to play simulations by itself: the program, and the files that it reads. The databases are large, so it gets the
// ground of only one map at a time.

import { createHash } from "node:crypto";
import { readdir, readFile, stat } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { createRequire } from "node:module";
import { join } from "node:path";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import initSqlJs, { type Database } from "sql.js";
import type { Land } from "../src/land.ts";

/** All of them are below this address. */
export const ADDRESS = "/simulation/";
/** Behind the number of a map: its terrain. */
export const LAND = "/land.json";
const BUILD = "tools/web-simulation/build.sh";
/** What `BUILD` makes. `home` is the folder of the repository. */
export const programForBrowser = (home: string) => join(home, "target/wasm32-wasip1/release/simulation.wasm");
const MISSIONS = "world/missions";
/** The bot for maps that are no missions is in there, and the rules by which skills are used. */
const OTHER_TEXTS = ["bots/auto", "skills"];
/** Ground that was recorded, in world.db. The later ones belong to the first. */
const RECORDED_GROUND = ["ground_link", "ground_height", "ground_piece"];

interface Packed {
  kind: string;
  tag: string;
  bytes: Buffer;
}

const pack = promisify(gzip);

async function packed(kind: string, bytes: Uint8Array): Promise<Packed> {
  const small = await pack(bytes);
  return { kind, tag: `"${createHash("sha256").update(small).digest("base64url")}"`, bytes: small };
}

/** Does something with a copy of a database. The file stays as it is. */
async function withCopy<T>(path: string, use: (db: Database) => T): Promise<T> {
  const sql = await initSqlJs({ locateFile: () => createRequire(import.meta.url).resolve("sql.js/dist/sql-wasm.wasm") });
  const db = new sql.Database(await readFile(path));
  try {
    return use(db);
  } finally {
    db.close();
  }
}

async function smaller(path: string, ...changes: string[]): Promise<Packed> {
  const bytes = await withCopy(path, (db) => {
    for (const change of [...changes, "VACUUM"]) db.run(change);
    return db.export();
  });
  return packed("application/vnd.sqlite3", bytes);
}

/** Bots, missions and rules for skills, by their path in the repository. */
export async function readTexts(home: string): Promise<Record<string, string>> {
  const texts: Record<string, string> = {};
  const add = async (path: string) => (texts[path] = await readFile(join(home, path), "utf8"));
  for (const folder of [MISSIONS, ...OTHER_TEXTS]) {
    const all = await readdir(join(home, folder), { recursive: true });
    const files = all.filter((it) => it.endsWith(".json"));
    await Promise.all(files.map((it) => add(`${folder}/${it.replaceAll("\\", "/")}`)));
  }
  // Each mission names the bot that plays it
  const missions = Object.keys(texts).filter((it) => it.startsWith(MISSIONS));
  await Promise.all(missions.map((it) => add((JSON.parse(texts[it]!) as { bot: string }).bot)));
  return texts;
}

/** The terrain of a map, for the picture under a simulation. `null` if it is not known. */
function landOf(db: Database, map: number): Land | null {
  const [row] = db.exec(`SELECT l.west, l.north, columns, terrain FROM landscape l JOIN map_place ON landscape = file WHERE map = ${map}`)[0]?.values ?? [];
  if (!row) return null;
  const [west, north, columns, terrain] = row;
  return { west: Number(west), north: Number(north), columns: Number(columns), terrain: Buffer.from(terrain as Uint8Array).toString("base64") };
}

/** The files by their names, or `null` if there is none with this name. `maps` gives the IDs of those that can be played. */
export function filesForBrowser(home: string, maps: () => Promise<number[]>): (name: string) => Promise<Packed | null> {
  const world = (name: string) => join(home, "world", name);
  const kept = new Map<string, { changed: string; file: Promise<Packed> }>();
  /** Made once, and again when one of the files that it is made of has changed. */
  const keep = async (key: string, of: string[], make: () => Promise<Packed>): Promise<Packed> => {
    const changed = (await Promise.all(of.map(async (path) => (await stat(path)).mtimeMs))).join(" ");
    let known = kept.get(key);
    if (known?.changed !== changed) {
      known = { changed, file: make() };
      known.file.catch(() => kept.delete(key));
      kept.set(key, known);
    }
    return known.file;
  };
  return async (name) => {
    if (name === "simulation.wasm") {
      return keep(name, [programForBrowser(home)], async () => packed("application/wasm", await readFile(programForBrowser(home))));
    }
    if (name === "texts.json") return packed("application/json", Buffer.from(JSON.stringify(await readTexts(home))));
    if (name === "world.db") {
      const known = (await maps()).join(",");
      const changes = RECORDED_GROUND.map((table) => `DELETE FROM ${table} WHERE map NOT IN (${known})`);
      return keep(`${name} with ${known}`, [world(name)], () => smaller(world(name), ...changes));
    }
    const [, map, of] = /^(\d{1,6})\/(ground\.db|props\.db|land\.json)$/.exec(name) ?? [];
    if (!map || !(await maps()).includes(Number(map))) return null;
    if (of === "land.json") {
      return keep(name, [world("ground.db")], async () => {
        const land = await withCopy(world("ground.db"), (db) => landOf(db, Number(map)));
        return packed("application/json", Buffer.from(JSON.stringify(land)));
      });
    }
    return keep(name, [world("ground.db"), world("props.db")], async () => {
      const place = `SELECT landscape FROM map_place WHERE map = ${map}`;
      if (of === "ground.db") return smaller(world("ground.db"), `DELETE FROM landscape WHERE file NOT IN (${place})`);
      const landscape = await withCopy(world("ground.db"), (db) => Number(db.exec(place)[0]?.values[0]?.[0] ?? -1));
      return smaller(world("props.db"), `DELETE FROM props WHERE landscape <> ${landscape}`);
    });
  };
}

/** Sends one of them. The browser asks each time whether it has changed. */
export async function sendFile(
  files: (name: string) => Promise<Packed | null>,
  name: string,
  request: IncomingMessage,
  response: ServerResponse,
) {
  let file: Packed | null;
  try {
    file = await files(name);
  } catch (error) {
    const isMissing = name === "simulation.wasm" && (error as NodeJS.ErrnoException).code === "ENOENT";
    if (!isMissing) throw error;
    const why = `The simulation for the browser is not built yet. Run "${BUILD}" in the folder of Rust4GW.`;
    return response.writeHead(503, { "content-type": "text/plain; charset=utf-8" }).end(why);
  }
  if (!file) return response.writeHead(404, { "content-type": "text/plain; charset=utf-8" }).end("There is nothing here.");
  response.setHeader("etag", file.tag);
  response.setHeader("cache-control", "no-cache");
  if (request.headers["if-none-match"]?.includes(file.tag)) return response.writeHead(304).end();
  // Every browser that can play it can unpack this
  response.writeHead(200, { "content-type": file.kind, "content-encoding": "gzip", "content-length": file.bytes.length });
  response.end(file.bytes);
}
