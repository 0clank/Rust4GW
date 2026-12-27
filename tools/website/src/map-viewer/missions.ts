// Missions. Their foes are drawn and switched apart from those of the land, because both can stand on the same ground.

import type { What } from "./names";
import type { Group } from "./world";

export type FoeLayer = "foesHard" | "foesNormal" | "missionHard" | "missionNormal";

export const FOES: Record<FoeLayer, { name: string; isMission: boolean; mode: "normal" | "hard" }> = {
  foesHard: { name: "Foes in hard mode", isMission: false, mode: "hard" },
  foesNormal: { name: "Foes in normal mode", isMission: false, mode: "normal" },
  missionHard: { name: "Mission foes in hard mode", isMission: true, mode: "hard" },
  missionNormal: { name: "Mission foes in normal mode", isMission: true, mode: "normal" },
};
export const foeLayers = Object.keys(FOES) as FoeLayer[];

export function foeLayerOf({ hard, mission }: Pick<Group, "hard" | "mission">): FoeLayer {
  if (mission === null) return hard ? "foesHard" : "foesNormal";
  return hard ? "missionHard" : "missionNormal";
}

/** An outpost has no foes, so those with the number of a mission outpost are the ones of the mission. */
export const isMission = (what: What | null) => what === "mission" || what === "mission outpost";
