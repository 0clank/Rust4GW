// Makes what the pages of the database load, before they are started: `npm run prepared`.

import { findHome } from "./home.ts";
import { prepare } from "./prepared.ts";

await prepare(findHome());
