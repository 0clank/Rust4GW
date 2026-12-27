// The guides that this browser has made stay there, so that they are there again without playing once more.

import type { Basics } from "../build-editor/facts";
import { readTeam } from "../build-editor/team";
import type { MeasuredMap } from "../measured/measured";
import type { Result } from "../measured/results";
import type { Kept as KeptRun } from "../measured/sums";
import { keep, readKept, Shelf } from "../site/kept";
import type { Entry } from "../team-finder/search";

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
  stranded: number;
  /** The best change that was found. */
  better: Entry | null;
}

const TEAM = "vanquish-guide.team";
const MOST = 200;
const GUIDES = new Shelf<KeptGuide>("vanquish-guide", { most: MOST, version: 1 });
/** What the guides are made of, to go on with it. It is large, and only read for that. */
const RUNS = new Shelf<KeptRun[]>("vanquish-guide.runs", { most: MOST, version: 1 });

const keyOf = ({ map, team }: Pick<KeptGuide, "map" | "team">) => `${map}/${team}`;

/** All of them, the newest one first. */
let guides: KeptGuide[] = [];
export async function readGuides(): Promise<void> {
  const all = await Promise.all((await GUIDES.keys()).map((key) => GUIDES.read(key)));
  guides = all.filter((it) => it !== null);
}
export const keptGuides = (): readonly KeptGuide[] => guides;
export function guideFor(basics: Basics, map: string, team: string): KeptGuide | null {
  const guide = guides.find((it) => it.map === map && it.team === team);
  if (!guide) return null;
  const changed = guide.better && readTeam(basics, guide.better.team);
  return { ...guide, better: guide.better && changed && { ...guide.better, team: changed } };
}

export function keepGuide(guide: KeptGuide, runs: KeptRun[]) {
  guides = [guide, ...guides.filter((it) => keyOf(it) !== keyOf(guide))];
  void GUIDES.keep(keyOf(guide), guide);
  void RUNS.keep(keyOf(guide), runs);
}
export function keepBetter(map: string, team: string, better: Entry) {
  const guide = guides.find((it) => it.map === map && it.team === team);
  if (!guide) return;
  guides = guides.map((it) => (it === guide ? { ...guide, better } : it));
  void GUIDES.keep(keyOf(guide), { ...guide, better });
}
/** The runs of a guide. None if they are gone, and then it has to be made again. */
export const runsOf = async (map: string, team: string): Promise<KeptRun[]> => (await RUNS.read(keyOf({ map, team }))) ?? [];

/** The team that somebody took along last, on any map. */
export const lastChoice = (): string | null => {
  const kept = readKept(TEAM);
  return typeof kept === "string" ? kept : null;
};
export const keepChoice = (team: string) => keep(TEAM, team);
