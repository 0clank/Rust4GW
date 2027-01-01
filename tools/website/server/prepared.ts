// What the pages of the database load. Making it takes half a minute, so it is kept in a folder until one of the databases changes.
// The container makes it while it is built, and the own computer when the page is started.

import { createHash } from "node:crypto";
import { chmod, mkdtemp, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { promisify } from "node:util";
import { gzip } from "node:zlib";
import { TOLD } from "../src/flight/told.ts";
import { KNOWN } from "../src/nick/known.ts";
import solos from "../src/nick/solo.json";
import type { Solo } from "../src/nick/solo.ts";
import { PLACES } from "../src/nick/places.ts";
import { WISHES } from "../src/nick/weeks.ts";
import { asPacked, type Packed } from "./browser.ts";
import { continentLand } from "./continent-land.ts";
import { readAll } from "./database.ts";
import { nickOf, rowOfWeek } from "./nick.ts";
import { OUR_TRIPS, OURS, WALKED } from "./ours.ts";
import { rowOf, toursOf } from "./tours.ts";

const FOLDER = "tools/website/prepared";
const SOURCES = ["world/world.db", "world/ground.db"];
/** Higher after each change of what is in the files. */
const VERSION = 27;
/** The pictures of the ground also have where our bots walk. */
const WAYS = createHash("sha256").update(JSON.stringify([...WALKED])).digest("hex");
/** The tours have the steps of our bots, and what somebody has written about a mission. */
const TOURS = createHash("sha256").update(JSON.stringify([OURS.routes.filter((it) => it.kind === "campaign"), TOLD])).digest("hex");
/** The weeks of Nicholas have our farms, those of the wikis and those of the simulation. */
const NICK = createHash("sha256").update(JSON.stringify([OURS.routes.filter((it) => it.kind === "farm"), KNOWN, solos, WISHES, PLACES])).digest("hex");
/** Says which databases the files are from. */
const FROM = "from.txt";

const pack = promisify(gzip);

async function sourcesOf(home: string): Promise<string> {
  const all = await Promise.all(SOURCES.map((it) => stat(join(home, it))));
  // A container only keeps the seconds
  return [VERSION, WAYS, TOURS, NICK, ...all.map((it) => `${it.size} ${Math.floor(it.mtimeMs / 1000)}`)].join("\n");
}

/** Makes the files unless they are there. `home` is the folder of the repository. */
export async function prepare(home: string): Promise<void> {
  const folder = join(home, FOLDER);
  const from = await sourcesOf(home);
  if ((await readFile(join(folder, FROM), "utf8").catch(() => "")) === from) return;
  const { files, outlines, coarse, floors, groups } = await readAll(home);
  const made = new Map<string, unknown>(Object.entries(files));
  for (const [map, outline] of outlines) made.set(`outlines-${map}`, outline);
  for (const [map, floor] of floors) made.set(`floors-${map}`, floor);
  for (const [map, own] of groups) made.set(`groups-${map}`, own);
  const tours = toursOf(files, OURS.routes, TOLD);
  made.set("tours", tours.map(rowOf));
  for (const tour of tours) made.set(`tour-${tour.slug}`, tour);
  const weeks = nickOf({ ...files, floors, trips: OUR_TRIPS, routes: OURS, solos: solos as unknown as Record<string, Solo[]> });
  made.set("nick", weeks.map(rowOfWeek));
  for (const week of weeks) made.set(`nick-${week.at}`, week);
  // All maps of a continent at once, by their numbers
  const continents = Map.groupBy(files.maps.maps.filter((it) => coarse.has(it.id)), (it) => it.continent);
  for (const [key, maps] of continents) {
    if (!key) continue;
    made.set(`outlines-${key}`, Object.fromEntries(maps.map(({ id }) => [id, coarse.get(id)])));
    made.set(`land-${key}`, await continentLand(home, key));
  }
  await putInto(folder, made, from);
}

/** Puts all files into the folder at once. `from` says which databases they are from. */
export async function putInto(folder: string, made: ReadonlyMap<string, unknown>, from: string): Promise<void> {
  // Whoever reads them meanwhile still gets the old ones
  // Each program has a folder of its own: when two of them made the files in the same one, some were missing in the end
  const fresh = await mkdtemp(`${folder}-new-`);
  // Such a folder is only for whoever has made it. In the container that is not the user that runs the server
  await chmod(fresh, 0o755);
  for (const [name, content] of made) await writeFile(join(fresh, `${name}.json.gz`), await pack(JSON.stringify(content)));
  await writeFile(join(fresh, FROM), from);
  await rm(folder, { recursive: true, force: true });
  await rename(fresh, folder).catch(async (error: unknown) => {
    // Another program was faster
    await rm(fresh, { recursive: true, force: true });
    if ((await readFile(join(folder, FROM), "utf8").catch(() => "")) !== from) throw error;
  });
}

/** The files by their address, such as `foes.json` or `outlines-239.json`. `null` if there is none with this name. */
export function preparedFiles(home: string): (name: string) => Promise<Packed | null> {
  let made: { from: string; done: Promise<void>; files: Map<string, Promise<Packed | null>> } | null = null;
  return async (name) => {
    if (!/^[a-z0-9-]+\.json$/.test(name)) return null;
    const from = await sourcesOf(home);
    if (made?.from !== from) {
      made = { from, done: prepare(home), files: new Map() };
      made.done.catch(() => (made = null));
    }
    const { done, files } = made;
    await done;
    let file = files.get(name);
    if (!file) {
      const read = readFile(join(home, FOLDER, `${name}.gz`));
      file = read.then((it) => asPacked("application/json", it), () => null);
      files.set(name, file);
    }
    return file;
  };
}
