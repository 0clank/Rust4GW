// Foes that are not there from the beginning, and how their groups are marked.

import type { Foe } from "./world";

export type Ambush = "ambushes" | "waves";

/** `sign` is on a triangle above the group. */
export const AMBUSHES: Record<Ambush, { name: string; sign: string }> = {
  ambushes: { name: "Ambushes", sign: "!" },
  waves: { name: "Come after a kill", sign: "+" },
};
export const ambushLayers = Object.keys(AMBUSHES) as Ambush[];

/**
 * Whether a foe comes out when somebody is near, or only when others of its group are dead. Null: it is there from the beginning.
 * One that was already walking when it was first seen came from somewhere else. The simulation has the same rule (simulate.rs).
 */
export function ambushOf({ appeared, walking, wave }: Pick<Foe, "appeared" | "walking" | "wave">): Ambush | null {
  if (wave > 0) return "waves";
  return appeared && !walking ? "ambushes" : null;
}
