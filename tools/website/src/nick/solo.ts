// The solo farms that worked in the simulation. scripts/nick/play.ts looks for them and writes solo.json.

import type { Point } from "../route-planner/way";
import farms from "./solo.json";

export interface Solo {
  map: number;
  /** Where the way begins. */
  outpost: number;
  profession: string;
  /** Of the build and its page, as in the presets of the build editor. */
  name: string;
  page: string;
  /** From corner to corner, and each step ends where the foes are. All foes on the way are killed as well. */
  steps: Point[][];
  /** How often it was played in the end, and how often nobody died. */
  runs: number;
  lived: number;
  /** In a run that went well, on average: how many of those that drop it died, and how long it took. */
  foes: number;
  seconds: number;
}

/** By what the foes drop, the fastest one first and each with another profession. */
export const SOLOS = farms as unknown as Record<string, Solo[]>;
