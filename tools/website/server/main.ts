// Starts the server of server/host.ts, as the container does. With `check` it only makes what takes long, and says whether
// everything is there to simulate.

import { resolve } from "node:path";
import { filesForBrowser } from "./browser.ts";
import { askProgramForBrowser, readPlayable } from "./facts.ts";
import { host } from "./host.ts";
import { prepare } from "./prepared.ts";

const port = Number(process.env.PORT) || 8080;
// Both this file and what is built from it are two folders below the repository
const home = resolve(import.meta.dirname, "../../..");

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

if (process.argv[2] === "check") {
  await check();
  process.exit(0);
}
const server = await host(home);
server.listen(port, () => {
  console.log(`The pages are on port ${port}.`);
});
// A container is stopped with this, and would otherwise be killed after 10 seconds
process.on("SIGTERM", () => process.exit(0));
