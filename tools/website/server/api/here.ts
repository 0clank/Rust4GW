// The public API of this server.

import { gunzip } from "node:zlib";
import { promisify } from "node:util";
import type { Files } from "../../src/site/data.ts";
import { answers } from "../answers.ts";
import { allPlaces, oneBoard, overallNow } from "../boards.ts";
import { tally } from "../counting.ts";
import { Limit } from "../limits.ts";
import { theStore } from "../store/open.ts";
import type { Around } from "./api.ts";
import type { Sources } from "./endpoints.ts";

const unpack = promisify(gunzip);

/** What was read of the large files, with the tag that says whether they have changed. The small ones of each map are read again each time. */
const known = new Map<string, { tag: string; content: Promise<unknown> }>();

async function read(name: string, isKept: boolean): Promise<unknown> {
  const file = await answers().file(`${name}.json`);
  if (!file) return null;
  const before = known.get(name);
  if (before?.tag === file.tag) return before.content;
  const content = unpack(file.bytes).then((it) => JSON.parse(it.toString()) as unknown);
  if (isKept) known.set(name, { tag: file.tag, content });
  return content;
}

export const SOURCES: Sources = {
  async file<K extends keyof Files>(name: K) {
    const content = await read(name, true);
    if (!content) throw new Error(`The file ${name}.json is not there.`);
    return content as Files[K];
  },
  part: async <T>(name: string) => (await read(name, false)) as T | null,
  facts: () => answers().facts(),
  places: async () => {
    const store = await theStore();
    return store && allPlaces(store);
  },
  board: async (place) => {
    const store = await theStore();
    return store && oneBoard(store, place);
  },
  overall: async (which) => overallNow(await theStore(), which),
};

const asking = new Limit(600, 10);
const loading = new Limit(10, 60);
/** `who` asks, as the address that they come from. */
export const here = (who: string): Around => ({ ...SOURCES, database: (name, request) => answers().database(name, request), who, count: (what) => tally(`api ${what}`), asking, loading });
