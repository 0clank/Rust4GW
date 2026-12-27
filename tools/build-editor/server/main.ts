// Starts the server of server/host.ts, as the container does.

import { resolve } from "node:path";
import { host } from "./host.ts";

const port = Number(process.env.PORT) || 8080;
// Both this file and what is built from it are two folders below the repository
const home = resolve(import.meta.dirname, "../../..");
const server = await host(home);
server.listen(port, () => {
  console.log(`The pages are on port ${port}.`);
});
// A container is stopped with this, and would otherwise be killed after 10 seconds
process.on("SIGTERM", () => process.exit(0));
