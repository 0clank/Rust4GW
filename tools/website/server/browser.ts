// What the browser needs to play simulations by itself: the program, and the files that it reads. The databases are large, so it gets only
// the ground of the maps that it plays on.

import { createHash } from "node:crypto";
import { readdir, readFile, stat } from "node:fs/promises";
import { createRequire } from "node:module";
import { join } from "node:path";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import initSqlJs, { type Database } from "sql.js";
import { run } from "../src/build-editor/program.ts";
import { UNPACKED } from "../src/site/download.ts";

/** All of them are below this address. */
export const ADDRESS = "/simulation/";
const BUILD = "tools/web-simulation/build.sh";
/** What `BUILD` makes. `home` is the folder of the repository. */
export const programForBrowser = (home: string) => join(home, "target/wasm32-wasip1/release/simulation.wasm");
const MISSIONS = "world/missions";
/** The bot for maps that are no missions is in there, and the rules by which skills are used. */
const OTHER_TEXTS = ["bots/auto", "skills"];
/** For a whole campaign, as crates/gw-simulate/src/campaign reads it. Its steps name bots for missions, and for titles two that bring faction points. */
const TEXTS_OF_CAMPAIGNS = ["bots/campaign", "bots/missions", "bots/titles", "world/campaigns"];
/** The files for it have this in front of their names. Only Factions can be simulated. */
const CAMPAIGN = "campaign/";
const FACTIONS = "Factions";
const FARMS = "bots/farms";
/** Only bots that begin with it can be simulated: crates/gw-simulate/src/farms.rs. */
const OF_SIMULATED = '"leave_outpost"';
/** Ground that was recorded, in world.db. The later ones belong to the first. */
const RECORDED_GROUND = ["ground_link", "ground_height", "ground_piece"];

/** So many maps a way can have: MOST_LEGS in src/route-planner/way.ts. */
const MOST_MAPS = 6;
/** Ways over several maps need files of their own. Of those, only the last ones are kept. */
const MOST_KEPT = 20;

export interface Packed {
  kind: string;
  tag: string;
  bytes: Buffer;
}

const pack = promisify(gzip);

/** `small` is packed already. */
export const asPacked = (kind: string, small: Buffer): Packed => ({
  kind,
  tag: `"${createHash("sha256").update(small).digest("base64url")}"`,
  bytes: small,
});

const packed = async (kind: string, bytes: Uint8Array): Promise<Packed> => asPacked(kind, await pack(bytes));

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

/** All files of these folders, by their path in the repository. */
async function textsIn(home: string, folders: readonly string[]): Promise<Record<string, string>> {
  const texts: Record<string, string> = {};
  for (const folder of folders) {
    const all = await readdir(join(home, folder), { recursive: true });
    const paths = all.filter((it) => it.endsWith(".json")).map((it) => `${folder}/${it.replaceAll("\\", "/")}`);
    await Promise.all(paths.map(async (path) => (texts[path] = await readFile(join(home, path), "utf8"))));
  }
  return texts;
}

/** Bots, missions and rules for skills. */
export async function readTexts(home: string): Promise<Record<string, string>> {
  const texts = await textsIn(home, [MISSIONS, FARMS, ...OTHER_TEXTS]);
  const add = async (path: string) => (texts[path] = await readFile(join(home, path), "utf8"));
  for (const [path, text] of Object.entries(texts)) {
    if (path.startsWith(FARMS) && !text.includes(OF_SIMULATED)) delete texts[path];
  }
  // Each mission names the bot that plays it
  const missions = Object.keys(texts).filter((it) => it.startsWith(MISSIONS));
  await Promise.all(missions.map((it) => add((JSON.parse(texts[it]!) as { bot: string }).bot)));
  return texts;
}

const textsOfCampaigns = (home: string) => textsIn(home, [MISSIONS, ...OTHER_TEXTS, ...TEXTS_OF_CAMPAIGNS]);

/** The IDs of all maps that the party of a campaign can get to, from the program for the browsers. */
async function mapsOfCampaign(home: string): Promise<number[]> {
  const program = await WebAssembly.compile(await readFile(programForBrowser(home)));
  const texts = Object.entries(await textsOfCampaigns(home)).map(([path, text]) => [path, Buffer.from(text)]);
  let maps: number[] = [];
  const error = await run({ program, files: Object.fromEntries(texts) }, ["campaign-maps", FACTIONS], (line) => (maps = JSON.parse(line) as number[]));
  if (error !== null) throw new Error(error);
  return maps;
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
  /** `world.db` with the recorded ground of only these maps. */
  const facts = (maps: readonly number[]) => smaller(world("world.db"), ...RECORDED_GROUND.map((table) => `DELETE FROM ${table} WHERE map NOT IN (${maps.join(",")})`));
  /** The ground of these maps, or what stands on it. */
  const land = async (maps: readonly number[], of: string) => {
    const placesIn = (table: string) => `SELECT landscape FROM ${table} WHERE map IN (${maps.join(",")})`;
    const places = `${placesIn("map_place")} UNION ${placesIn("mission_ground")}`;
    if (of === "ground") return smaller(world("ground.db"), `DELETE FROM landscape WHERE file NOT IN (${places})`);
    const landscapes = await withCopy(world("ground.db"), (db) => (db.exec(places)[0]?.values ?? []).map(([it]) => Number(it)));
    return smaller(world("props.db"), `DELETE FROM props WHERE landscape NOT IN (${landscapes.join(",")})`);
  };
  const ofCampaign = async (name: string): Promise<Packed | null> => {
    if (name === "texts.json") return packed("application/json", Buffer.from(JSON.stringify(await textsOfCampaigns(home))));
    const [, of] = /^(world|ground|props)\.db$/.exec(name) ?? [];
    if (!of) return null;
    return keep(CAMPAIGN + name, [programForBrowser(home), world("world.db"), world("ground.db"), world("props.db")], async () => {
      const maps = await mapsOfCampaign(home);
      return of === "world" ? facts(maps) : land(maps, of);
    });
  };
  return async (name) => {
    if (name.startsWith(CAMPAIGN)) return ofCampaign(name.slice(CAMPAIGN.length));
    if (name === "simulation.wasm") {
      return keep(name, [programForBrowser(home)], async () => packed("application/wasm", await readFile(programForBrowser(home))));
    }
    if (name === "texts.json") return packed("application/json", Buffer.from(JSON.stringify(await readTexts(home))));
    if (name === "world.db") {
      const known = await maps();
      return keep(`${name} with ${known.join(",")}`, [world(name)], () => facts(known));
    }
    const [, list = "", of] = /^(\d{1,6}(?:-\d{1,6})*)\/(ground|props)\.db$/.exec(name) ?? [];
    const wanted = list.split("-").map(Number);
    const known = await maps();
    // Each once and in their order, so that the same maps have only one address
    const isInOrder = wanted.every((it, at) => at === 0 || wanted[at - 1]! < it);
    if (!list || wanted.length > MOST_MAPS || !isInOrder || !wanted.every((it) => known.includes(it))) return null;
    if (wanted.length > 1) {
      // The one that was asked for last is the last one
      const own = kept.get(name);
      if (own) kept.delete(name) && kept.set(name, own);
      const others = [...kept.keys()].filter((it) => it !== name && it.split("/")[0]!.includes("-"));
      for (const old of others.slice(0, Math.max(0, others.length + 1 - MOST_KEPT))) kept.delete(old);
    }
    return keep(name, [world("ground.db"), world("props.db")], () => land(wanted, of!));
  };
}

/** One of them for the browser, which asks each time whether it has changed. */
export async function answerFile(files: (name: string) => Promise<Packed | null>, name: string, request: Request): Promise<Response> {
  try {
    return answerPacked(await files(name), request);
  } catch (error) {
    const isMissing = name === "simulation.wasm" && (error as NodeJS.ErrnoException).code === "ENOENT";
    if (!isMissing) throw error;
    return new Response(`The simulation for the browser is not built yet. Run "${BUILD}" in the folder of Rust4GW.`, { status: 503 });
  }
}

export const nothing = () => new Response("There is nothing here.", { status: 404 });

/** The last four bytes of a packed file say how long it is unpacked. */
const unpackedSize = (bytes: Buffer) => (bytes.length < 18 ? 0 : bytes.readUInt32LE(bytes.length - 4));

export function answerPacked(file: Packed | null, request: Request): Response {
  if (!file) return nothing();
  const headers: Record<string, string> = { etag: file.tag, "cache-control": "no-cache" };
  if (request.headers.get("if-none-match")?.includes(file.tag)) return new Response(null, { status: 304, headers });
  // Every browser that can play it can unpack this
  Object.assign(headers, { "content-type": file.kind, "content-encoding": "gzip", "content-length": String(file.bytes.length), [UNPACKED]: String(unpackedSize(file.bytes)) });
  return new Response(new Uint8Array(file.bytes), { headers });
}
