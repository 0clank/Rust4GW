// What the known teams did in the simulation on each map in hard mode. scripts/measure makes it, and the team finder and the pages of the
// foes show it. The vanquish guide has the same for the own team, from its runs in the browser.

/** A part of all, from 0 to 1. */
export type Share = [name: string, share: number];

export interface MeasuredTeam {
  /** See `candidates` in known.ts. */
  key: string;
  name: string;
  /** The professions of its members, the player first. */
  classes: string[];
  /** Of a team that was made smaller for this map: the one it is from, and who is left of it. */
  from?: { key: string; members: number[] };
  runs: number;
  /** In how many of them no foe was left. */
  cleared: number;
  /** Of the whole party, for each run. */
  deaths: number;
  /** Of the runs in which no foe was left. Nothing if there was none. */
  seconds: number | null;
  /** Foes that were left, for each run. */
  left: number;
}

/** A group of foes that kills. */
export interface Danger {
  /** The number of the group on this map, as in the map viewer. */
  group: number;
  at: [x: number, y: number];
  foes: [name: string, count: number][];
  boss: string | null;
  /** Members of the party that died there, in all runs. */
  deaths: number;
  /** Fights in which nearly all of them died. */
  wipes: number;
  /** Health that the party lost in fights there, for each run. */
  harm?: number;
  /** Who killed them. If nobody died, who did the harm. */
  by: Share[];
  /** What took their health in the last seconds. "" is an attack without a skill. */
  skills: Share[];
}

export interface MeasuredMap {
  map: number;
  /** All runs of all teams. */
  runs: number;
  /** How many can go there. */
  party: number;
  /** Not all of the map is in the database, so nobody can clear it. */
  isPart?: boolean;
  /** The best one is the first. */
  teams: MeasuredTeam[];
  /** Where the best team went in its fastest run. */
  way: [x: number, y: number][];
  /** Those with the most deaths first. */
  dangers: Danger[];
}

export interface MeasuredFoe {
  /** Members of the party that it killed, in all runs. */
  deaths: number;
  /** The same for each map, by its part of the address. */
  maps: [map: string, deaths: number][];
  skills: Share[];
}

/** A build for the player with the heroes of the best known team. */
export interface MeasuredPlayer extends Pick<MeasuredTeam, "runs" | "cleared" | "deaths" | "seconds" | "left"> {
  /** See `playerBuilds` in known.ts. */
  key: string;
  profession: string;
}

export interface Players {
  /** The maps that they played, by their parts of the address. */
  maps: string[];
  /** Of each class the best one first. */
  builds: MeasuredPlayer[];
}

/** What the heroes of the known teams did in hard mode with a player who has nothing, by the part of the address of each map. The best ones first. */
export type MeasuredHeroes = Record<string, Pick<MeasuredTeam, "key" | "runs" | "cleared" | "deaths" | "seconds" | "left">[]>;

export interface Overview {
  /** By the part of the address of each map. */
  maps: Record<string, { runs: number; party: number; isPart?: boolean; best: MeasuredTeam }>;
  /** Who is left of a team in a party of four or six, by the key of the team. */
  smaller: Record<string, Record<string, number[]>>;
  /** By name. */
  foes: Record<string, MeasuredFoe>;
}

const files = import.meta.glob<{ default: unknown }>(["./maps/*.json", "./overview.json", "./players.json", "./heroes.json"]);

export const isMeasured = (map: string) => `./maps/${map}.json` in files;

const read = async <T,>(name: string) => {
  const file = files[name];
  return file ? ((await file()).default as T) : null;
};
/** Nothing if nobody can play there yet. */
export const loadMeasured = (map: string) => read<MeasuredMap>(`./maps/${map}.json`);
export const loadPlayers = () => read<Players>("./players.json");
export const loadHeroes = () => read<MeasuredHeroes>("./heroes.json");
export const loadOverview = () => read<Overview>("./overview.json");
