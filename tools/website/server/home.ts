// Where the repository is.

import { existsSync } from "node:fs";
import { dirname, join } from "node:path";

/** This code runs from different folders: as it is written here, built for a server, or built for a script. */
export function findHome(from: string = import.meta.dirname): string {
  for (let folder = from; ; folder = dirname(folder)) {
    if (existsSync(join(folder, "world/world.db"))) return folder;
    if (dirname(folder) === folder) throw new Error(`There is no folder with world/world.db above ${from}.`);
  }
}
