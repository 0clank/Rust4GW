// What the page asks its server for: the facts from the database, simulations, and what it needs to simulate by itself.

import { stat } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { join } from "node:path";
import type { Facts } from "../src/facts.ts";
import { ADDRESS, filesForBrowser, sendFile } from "./browser.ts";
import { readFacts } from "./facts.ts";
import { programIn, simulate, type Turns } from "./simulate.ts";

/** Says whether it has answered. `home` is the folder of the repository. */
export type Answers = (request: IncomingMessage, response: ServerResponse) => Promise<boolean>;

/** Without `turns`, everybody can play as much as they like at the same time. */
export function answersFrom(home: string, turns?: Turns): Answers {
  let read: { changed: string; facts: Promise<Facts> } | null = null;
  // The simulation says which maps it can play, also by the files of the missions
  const sources = [join(home, "world/world.db"), join(home, "world/missions"), programIn(home)];
  const timeOf = (path: string) => stat(path).then((it) => it.mtimeMs, () => 0);
  const facts = async () => {
    const changed = (await Promise.all(sources.map(timeOf))).join(" ");
    if (read?.changed !== changed) {
      read = { changed, facts: readFacts(home) };
      read.facts.catch(() => (read = null));
    }
    return read.facts;
  };
  const files = filesForBrowser(home, async () => (await facts()).maps.map((it) => it.id));

  return async (request, response) => {
    const { pathname } = new URL(request.url ?? "/", "http://localhost");
    if (pathname === "/facts.json") {
      const text = JSON.stringify(await facts());
      response.writeHead(200, { "content-type": "application/json", "cache-control": "no-store" }).end(text);
    } else if (pathname === "/simulate") await simulate(home, request, response, turns);
    else if (pathname.startsWith(ADDRESS)) await sendFile(files, pathname.slice(ADDRESS.length), request, response);
    else return false;
    return true;
  };
}
