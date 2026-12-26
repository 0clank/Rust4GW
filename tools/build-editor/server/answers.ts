// What the page asks its server for: the facts from the database, and simulations.

import { stat } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { join } from "node:path";
import type { Facts } from "../src/facts.ts";
import { readFacts } from "./facts.ts";
import { simulate, type Turns } from "./simulate.ts";

/** Says whether it has answered. `home` is the folder of the repository. */
export type Answers = (request: IncomingMessage, response: ServerResponse) => Promise<boolean>;

/** Without `turns`, everybody can play as much as they like at the same time. */
export function answersFrom(home: string, turns?: Turns): Answers {
  let read: { changed: number; facts: Promise<Facts> } | null = null;
  const facts = async () => {
    const changed = (await stat(join(home, "world/world.db"))).mtimeMs;
    if (read?.changed !== changed) {
      read = { changed, facts: readFacts(home) };
      read.facts.catch(() => (read = null));
    }
    return read.facts;
  };

  return async (request, response) => {
    const { pathname } = new URL(request.url ?? "/", "http://localhost");
    if (pathname === "/facts.json") {
      const text = JSON.stringify(await facts());
      response.writeHead(200, { "content-type": "application/json", "cache-control": "no-store" }).end(text);
    } else if (pathname === "/simulate") await simulate(home, request, response, turns);
    else return false;
    return true;
  };
}
