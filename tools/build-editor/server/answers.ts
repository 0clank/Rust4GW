// What the page asks its server for: the facts from the database, and simulations or what it needs to simulate by itself.

import { stat } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { join } from "node:path";
import type { Facts, Where } from "../src/facts.ts";
import { ADDRESS, filesForBrowser, LAND, programForBrowser, sendFile } from "./browser.ts";
import { readFacts } from "./facts.ts";
import { programIn, simulate } from "./simulate.ts";

/** Says whether it has answered. `home` is the folder of the repository. */
export type Answers = (request: IncomingMessage, response: ServerResponse) => Promise<boolean>;

/** A server that others can reach has no simulations of its own, so there the browser plays them. */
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
  const files = filesForBrowser(home, async () => (await facts()).maps.map((it) => it.id));

  return async (request, response) => {
    const { pathname } = new URL(request.url ?? "/", "http://localhost");
    if (pathname === "/facts.json") {
      const text = JSON.stringify(await facts());
      response.writeHead(200, { "content-type": "application/json", "cache-control": "no-store" }).end(text);
    } else if (plays === "server" && pathname === "/simulate") await simulate(home, request, response);
    else if (pathname.startsWith(ADDRESS) && (plays === "browser" || pathname.endsWith(LAND))) {
      // The terrain is for the picture of the map, whoever plays
      await sendFile(files, pathname.slice(ADDRESS.length), request, response);
    } else return false;
    return true;
  };
}
