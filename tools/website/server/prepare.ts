// Makes what the pages of the database load, before they are started: `npm run prepared`.

import { resolve } from "node:path";
import { prepare } from "./prepared.ts";

await prepare(resolve(import.meta.dirname, "../../.."));
