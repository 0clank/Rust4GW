// How the teams for beginners did in the simulation. scripts/beginner/play.ts plays them and writes results.json.

import results from "./results.json";
import type { TeamKey } from "./teams";

/** Where they play, areas around Kaineng Center, and missions of Factions from the first one of the mainland to the last one. */
export const PLACES = [
  { map: 232, slug: "shadows-passage", name: "Shadow's Passage", isMission: false },
  { map: 240, slug: "bukdek-byway", name: "Bukdek Byway", isMission: false },
  { map: 31, slug: "xaquang-skyway", name: "Xaquang Skyway", isMission: false },
  { map: 199, slug: "maishang-hills", name: "Maishang Hills", isMission: false },
  { map: 215, slug: "vizunah-square", name: "Vizunah Square", isMission: true },
  { map: 217, slug: "tahnnakai-temple", name: "Tahnnakai Temple", isMission: true },
  { map: 226, slug: "imperial-sanctum", name: "Imperial Sanctum", isMission: true },
] as const;

export interface Result {
  runs: number;
  won: number;
  /** Of the whole party, in all runs. */
  deaths: number;
}
export interface Results {
  /** In normal mode, by the team, the number of the map and the class of the player. */
  normal: Record<TeamKey, Record<string, Record<string, Result>>>;
  /** What the strongest team does in hard mode, in all of the areas together. */
  hard: Result;
}
export const RESULTS = results as Results;

export function sumOf(all: readonly (Result | undefined)[]): Result {
  const sum = { runs: 0, won: 0, deaths: 0 };
  for (const it of all) {
    if (!it) continue;
    sum.runs += it.runs;
    sum.won += it.won;
    sum.deaths += it.deaths;
  }
  return sum;
}
