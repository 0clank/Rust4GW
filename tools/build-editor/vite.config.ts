import { stat } from "node:fs/promises";
import { join, resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import type { Facts } from "./src/facts.ts";
import { readFacts } from "./server/facts.ts";
import { simulate } from "./server/simulate.ts";
import { Wiki } from "./server/wiki.ts";

const home = resolve(import.meta.dirname, "../..");

/** What the page asks its server for: the facts from the database, pictures and descriptions from the wiki, and simulations. */
function server(): Plugin {
  let read: { changed: number; facts: Promise<Facts> } | null = null;
  const facts = async () => {
    const changed = (await stat(join(home, "world/world.db"))).mtimeMs;
    if (read?.changed !== changed) {
      read = { changed, facts: readFacts(home) };
      read.facts.catch(() => (read = null));
    }
    return read.facts;
  };
  let wiki: Promise<Wiki> | null = null;
  const openWiki = () => (wiki ??= facts().then((it) => new Wiki(join(home, "data"), it.skillNames)));
  return {
    name: "rust4gw",
    configureServer({ middlewares }) {
      middlewares.use((request, response, next) => {
        const address = new URL(request.url ?? "/", "http://localhost");
        const json = (value: unknown) => {
          response.setHeader("content-type", "application/json");
          response.setHeader("cache-control", "no-store");
          response.end(JSON.stringify(value));
        };
        const answer = async () => {
          const picture = /^\/wiki\/picture\/(\d+)\.jpg$/.exec(address.pathname);
          if (address.pathname === "/facts.json") return json(await facts());
          if (address.pathname === "/simulate") return simulate(home, request, response);
          if (address.pathname === "/wiki/descriptions") {
            const ids = (address.searchParams.get("ids") ?? "").split(",").map(Number).filter(Number.isInteger);
            return json(await (await openWiki()).describe(ids.slice(0, 500)));
          }
          if (picture) {
            const bytes = await (await openWiki()).picture(Number(picture[1]));
            response.statusCode = bytes ? 200 : 404;
            if (bytes) {
              response.setHeader("content-type", "image/jpeg");
              response.setHeader("cache-control", "max-age=604800");
            }
            return response.end(bytes ?? undefined);
          }
          next();
        };
        answer().catch(next);
      });
    },
  };
}

export default defineConfig({
  plugins: [server()],
  appType: "mpa",
  // The map viewer has 5173
  server: { port: 5180, strictPort: true },
});
