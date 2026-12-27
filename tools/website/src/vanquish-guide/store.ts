// The guides that this browser has made stay there, so that they are there again without playing once more.

import type { MeasuredMap } from "../measured/measured";
import type { Result } from "../measured/results";
import { keep, readKept } from "../site/now";

export interface KeptGuide {
  /** The part of the address of its map. */
  map: string;
  /** The key of the team. Another one if somebody changes the team. */
  team: string;
  sum: MeasuredMap;
  /** Its runs, to compare changes with. */
  own: Result;
  costs: number[];
  /** In so many runs the player was dead and nobody could help. */
  stranded?: number;
}

const KEY = "vanquish-guide";
const TEAM = "vanquish-guide.team";
const MOST = 20;

const isGuide = (it: unknown): it is KeptGuide => {
  const { map, team, sum, costs } = (it ?? {}) as Partial<KeptGuide>;
  return typeof map === "string" && typeof team === "string" && Array.isArray(sum?.dangers) && Array.isArray(sum.teams) && sum.teams.length > 0 && Array.isArray(costs);
};

/** The newest one first. */
export function keptGuides(): KeptGuide[] {
  const all = readKept(KEY);
  return Array.isArray(all) ? all.filter(isGuide) : [];
}
export const guideFor = (map: string, team: string): KeptGuide | null => keptGuides().find((it) => it.map === map && it.team === team) ?? null;

export function keepGuide(guide: KeptGuide) {
  const others = keptGuides().filter((it) => it.map !== guide.map || it.team !== guide.team);
  keep(KEY, [guide, ...others].slice(0, MOST));
}

/** The team that somebody took along last, on any map. */
export const lastChoice = (): string | null => {
  const kept = readKept(TEAM);
  return typeof kept === "string" ? kept : null;
};
export const keepChoice = (team: string) => keep(TEAM, team);
