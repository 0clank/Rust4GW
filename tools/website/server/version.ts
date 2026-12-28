// Which simulation this is. Two runs with the same seed only end the same in the same version, so each run is kept with it.

import { createHash } from "node:crypto";
import { readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { programForBrowser, readTexts } from "./browser.ts";

const largeFiles = (home: string) => [programForBrowser(home), ...["world.db", "ground.db", "props.db"].map((it) => join(home, "world", it))];

/** Made of everything that a browser gets from server/browser.ts. */
async function versionOf(home: string): Promise<string> {
  const hash = createHash("sha256");
  for (const path of largeFiles(home)) hash.update(await readFile(path));
  const texts = Object.entries(await readTexts(home)).sort(([a], [b]) => (a < b ? -1 : 1));
  hash.update(JSON.stringify(texts));
  return hash.digest("base64url").slice(0, 12);
}

/** Read again when one of the large files has changed. */
export function versionIn(home: string): () => Promise<string> {
  let known: { changed: string; version: Promise<string> } | null = null;
  return async () => {
    const changed = (await Promise.all(largeFiles(home).map(async (it) => (await stat(it)).mtimeMs))).join(" ");
    if (known?.changed !== changed) {
      known = { changed, version: versionOf(home) };
      known.version.catch(() => (known = null));
    }
    return known.version;
  };
}
