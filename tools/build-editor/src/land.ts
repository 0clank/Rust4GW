// The terrain of a map, for the picture under a simulation.

import { STEP, unpackTerrain } from "../../map-viewer/src/landscape";
import { mountains } from "../../map-viewer/src/terrain";

/** What the server sends: ground.db, `landscape`. */
export interface Land {
  /** The edges, in units of the game. */
  west: number;
  north: number;
  /** Heights in a row. */
  columns: number;
  /** Packed heights as base64. */
  terrain: string;
}

/** A picture and where it lies, in units of the game. */
export interface Scenery {
  address: string;
  west: number;
  north: number;
  width: number;
  height: number;
}

const known = new Map<number, Promise<Scenery | null>>();

async function draw(map: number): Promise<Scenery | null> {
  const answer = await fetch(`/simulation/${map}/land.json`);
  const land = answer.ok ? ((await answer.json()) as Land | null) : null;
  if (!land) return null;
  const terrain = await unpackTerrain(Uint8Array.from(atob(land.terrain), (it) => it.charCodeAt(0)), land.columns);
  const picture = await mountains(terrain).convertToBlob();
  return {
    address: URL.createObjectURL(picture),
    // The heights are points, and each one is in the middle of its pixel
    west: land.west - STEP / 2,
    north: land.north + STEP / 2,
    width: terrain.columns * STEP,
    height: terrain.rows * STEP,
  };
}

/** `null` if nothing is known about it. Then the map is shown without its mountains. */
export function sceneryOf(map: number): Promise<Scenery | null> {
  let found = known.get(map);
  if (!found) {
    found = draw(map).catch(() => null);
    known.set(map, found);
  }
  return found;
}
