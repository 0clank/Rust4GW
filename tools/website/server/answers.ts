// What the pages ask their server for: the facts from the database, and simulations or what they need to simulate by themselves.

import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import { join } from "node:path";
import { Readable } from "node:stream";
import { VERSION } from "../src/build-editor/equipment.ts";
import type { Facts, Where } from "../src/build-editor/facts";
import { UNPACKED } from "../src/site/download.ts";
import { answerFile, answerPacked, filesForBrowser, nothing, programForBrowser, type Packed } from "./browser.ts";
import { readFacts } from "./facts.ts";
import { frozenFileOf } from "./frozen.ts";
import { findHome } from "./home.ts";
import { preparedFiles } from "./prepared.ts";
import { programIn, simulate } from "./simulate.ts";
import { stagesIn } from "./stage.ts";
import { theStore } from "./store/open.ts";
import { versionIn } from "./version.ts";

/** The databases that the map viewer asks for, by their path in the repository. Nothing else of it can be read by anybody. */
const DATABASES = { world: "world/world.db", ground: "world/ground.db" };

export interface Answers {
  facts: () => Promise<Facts>;
  factsFile: () => Promise<Response>;
  /** What the pages of the database load, such as `foes.json`. */
  data: (name: string, request: Request) => Promise<Response>;
  /** The same as a file, for the server itself. */
  file: (name: string) => Promise<Packed | null>;
  /** What a browser needs to simulate, such as `simulation.wasm`. */
  simulation: (name: string, request: Request) => Promise<Response>;
  /** The same for the server itself, which keeps it for a contest: server/frozen.ts */
  packed: (name: string) => Promise<Packed | null>;
  /** Of the simulation for browsers. */
  version: () => Promise<string>;
  simulate: (request: Request) => Promise<Response>;
  database: (name: keyof typeof DATABASES, request: Request) => Promise<Response>;
  /** The land of a map in 3D, such as `215`: server/stage.ts. */
  stage: (name: string, request: Request) => Promise<Response>;
}

/** A server that others can reach has no simulations of its own, so there the browser plays them. `home` is the folder of the repository. */
export function answersFrom(home: string, plays: Where): Answers {
  let read: { changed: string; facts: Promise<Facts> } | null = null;
  // The simulation says which maps it can play, also by the files of the missions
  const sources = [join(home, "world/world.db"), join(home, "world/missions"), plays === "browser" ? programForBrowser(home) : programIn(home)];
  const timeOf = (path: string) => stat(path).then((it) => it.mtimeMs, () => 0);
  const facts = async () => {
    const changed = (await Promise.all(sources.map(timeOf))).join(" ");
    if (read?.changed !== changed) {
      read = { changed, facts: readFacts(home, plays) };
      read.facts.catch(() => (read = null));
    }
    return read.facts;
  };
  const prepared = preparedFiles(home);
  const version = versionIn(home);
  const stages = stagesIn(home);
  const files = filesForBrowser(home, async () => (await facts()).maps.map((it) => it.id));

  return {
    facts,
    factsFile: async () => {
      const text = Buffer.from(JSON.stringify(await facts()));
      return new Response(text, { headers: { "content-type": "application/json", "cache-control": "no-store", [UNPACKED]: String(text.length) } });
    },
    data: async (name, request) => answerPacked(await prepared(name), request),
    file: prepared,
    simulation: async (name, request) => {
      if (plays !== "browser") return nothing();
      const answer = await answerFile(files, name, request);
      if (answer.ok || answer.status === 304) answer.headers.set(VERSION, await version());
      return answer;
    },
    packed: files,
    version,
    stage: async (name, request) => answerPacked(await (/^[a-z]+$/.test(name) ? prepared(`land-${name}.json`) : stages(name)), request),
    simulate: async (request) => (plays === "server" ? simulate(home, request) : nothing()),
    database: async (name, request) => {
      const path = join(home, DATABASES[name]);
      const { size, mtimeMs } = await stat(path);
      const tag = `"${size.toString(36)}-${Math.round(mtimeMs).toString(36)}"`;
      const headers = { etag: tag, "cache-control": "no-cache", "content-type": "application/octet-stream" };
      if (request.headers.get("if-none-match")?.includes(tag)) return new Response(null, { status: 304, headers });
      const content = Readable.toWeb(createReadStream(path)) as ReadableStream<Uint8Array>;
      return new Response(content, { headers: { ...headers, "content-length": String(size) } });
    },
  };
}

let own: Answers | null = null;
/** Those of this server. On the own computer, with `npm run dev`, the server plays: it is faster, and nobody else can reach it. */
export const answers = (): Answers => (own ??= answersFrom(findHome(), import.meta.env.DEV ? "server" : "browser"));

/** Kept for some minutes: whoever takes part loads all of them, and they are read from the database in pieces. */
const THAWED = 10 * 60_000;
const thawed = new Map<string, { until: number; file: ReturnType<typeof frozenFileOf> }>();
/** One of the files that a contest is played with. */
export async function answerFrozen(name: string, file: string, request: Request): Promise<Response> {
  const store = await theStore();
  if (!store) return new Response("The database does not answer. Try again in a minute.", { status: 503 });
  const now = Date.now();
  for (const [key, { until }] of thawed) if (until <= now) thawed.delete(key);
  const key = `${name}/${file}`;
  let known = thawed.get(key);
  if (!known) {
    known = { until: now + THAWED, file: frozenFileOf(store, name, file) };
    thawed.set(key, known);
    known.file.then((it) => void (it ?? thawed.delete(key)), () => thawed.delete(key));
  }
  const found = await known.file;
  if (!found) return new Response("The simulation of this contest is not kept any more.", { status: 404 });
  const answer = answerPacked(found, request);
  answer.headers.set(VERSION, found.version);
  return answer;
}
