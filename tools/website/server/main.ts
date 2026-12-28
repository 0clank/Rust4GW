// Starts the server of server/host.ts, as the container does. With `check` it only makes what takes long, and says whether
// everything is there to simulate. With `play` it plays runs for the server: server/player.ts.

import { join } from "node:path";
import { pathToFileURL } from "node:url";
import type { FetchHandler } from "srvx";
import { filesForBrowser } from "./browser.ts";
import { askProgramForBrowser, readPlayable } from "./facts.ts";
import { findHome } from "./home.ts";
import { host } from "./host.ts";
import { PLAY, playForServer } from "./player.ts";
import { prepare } from "./prepared.ts";

const port = Number(process.env.PORT) || 8080;
const home = findHome();

/** Makes all that the page loads to play on one map. Ends with an error if a file is missing. */
async function check() {
  const maps = await readPlayable(home, await askProgramForBrowser(home));
  const [map] = maps;
  if (!map) throw new Error("There is no map to play on.");
  await prepare(home);
  const files = filesForBrowser(home, async () => [map.id]);
  for (const name of ["simulation.wasm", "world.db", "texts.json", `${map.id}/ground.db`, `${map.id}/props.db`]) {
    if (!(await files(name))) throw new Error(`There is no ${name}.`);
  }
  console.log(`Everything is there to play on ${maps.length} maps.`);
}

async function serve() {
  const built = join(home, "tools/website/dist");
  /** What src/server.ts exports. */
  const app = (await import(pathToFileURL(join(built, "server/server.js")).href)) as { default: { fetch: FetchHandler }; begin: (own: { script: string; port: number }) => void };
  const server = await host(join(built, "client"), app.default.fetch);
  server.listen(port, () => {
    console.log(`The pages are on port ${port}.`);
    app.begin({ script: process.argv[1]!, port });
  });
  // A container is stopped with this, and would otherwise be killed after 10 seconds
  process.on("SIGTERM", () => process.exit(0));
}

if (process.argv[2] === "check") {
  await check();
  process.exit(0);
} else if (process.argv[2] === PLAY) playForServer();
else await serve();
