// Brings the land of a map in 3D from the server. The browser keeps the file, and the last few lands are kept worked out.

import { stageOf, type Stage } from "../cinema/film";
import { Land } from "../cinema/land";
import type { OutpostGround } from "../site/data";
import { read, type Progress } from "../site/download";

/** Going back to the map before is quick with this. */
const MOST_KEPT = 3;

export type LandKey = number | OutpostGround;

const kept = new Map<LandKey, Promise<Land>>();

async function fetchLand(map: LandKey, told?: (progress: Progress) => void): Promise<Land> {
  const answer = await fetch(stageOf(map));
  if (answer.status === 404) throw new Error("Nobody knows the ground of this map.");
  if (!answer.ok) throw new Error(`The server did not send the land (${answer.status}).`);
  return new Land(JSON.parse(new TextDecoder().decode(await read(answer, told ?? (() => {})))) as Stage);
}

export function loadLand(map: LandKey, told?: (progress: Progress) => void): Promise<Land> {
  const land = kept.get(map) ?? fetchLand(map, told);
  kept.delete(map);
  kept.set(map, land);
  land.catch(() => kept.delete(map));
  for (const old of [...kept.keys()].slice(0, Math.max(0, kept.size - MOST_KEPT))) kept.delete(old);
  return land;
}
