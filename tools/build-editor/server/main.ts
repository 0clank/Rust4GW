// Starts the server of server/host.ts, as the container does.

import { resolve } from "node:path";
import { host } from "./host.ts";
import { Turns } from "./simulate.ts";

const { PASSWORD, WITHOUT_LOGIN, PORT, SIMULATIONS_AT_ONCE } = process.env;
const MOST_WAITING = 5;

const isOpen = WITHOUT_LOGIN === "yes";
if (!PASSWORD && !isOpen) {
  console.error("Set PASSWORD, or WITHOUT_LOGIN=yes if everybody may use the pages and start simulations.");
  process.exit(1);
}
const atOnce = Math.max(1, Math.trunc(Number(SIMULATIONS_AT_ONCE)) || 1);
const port = Number(PORT) || 8080;
// Both this file and what is built from it are two folders below the repository
const home = resolve(import.meta.dirname, "../../..");
const server = await host(home, isOpen ? null : PASSWORD!, new Turns(atOnce, MOST_WAITING));
server.listen(port, () => {
  console.log(`The pages are on port ${port}, ${isOpen ? "for everybody" : "with a login"}. Simulations at once: ${atOnce}`);
});
// A container is stopped with this, and would otherwise be killed after 10 seconds
process.on("SIGTERM", () => process.exit(0));
