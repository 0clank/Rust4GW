// Each run that this browser has played goes through here, so that whoever plays it does not have to know who wants it.

import type { Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";

export interface Heard {
  /** With its map, its farm and its mode. */
  team: Team;
  run: Run;
  /** Of the simulation: build-editor/equipment.ts */
  version: string | null;
}

type Hear = (one: Heard) => void;
let hearer: Hear | null = null;

export const hearRuns = (hear: Hear) => void (hearer = hear);
export const tellRun: Hear = (one) => hearer?.(one);
