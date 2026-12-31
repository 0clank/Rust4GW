// What the pages and the server both know of the leaderboards: which runs count, and what a line of a leaderboard says.
//
// The same team with the same seed always plays the same run. So a run that a visitor sends can be played again, and nobody can choose
// the lucky ones: only runs count that follow on each other from the first seed of a series.

import { deathsIn, isSuccess, lengthOf, type Run } from "../build-editor/runs";
import type { Member, Mode, Team } from "../build-editor/team";
import type { Result } from "../measured/results";
import { textOf } from "../site/same";

/** The first seeds of the two series: that of the build editor, and that of the pages that look for a good team. */
export const SERIES = [1, 1_001] as const;
/** So many runs of a series count. */
export const MOST_COUNTED = 100;
export const isCounted = (seed: number) => SERIES.some((first) => seed >= first && seed < first + MOST_COUNTED);

/** How a run ended. */
export interface Outcome {
  isCleared: boolean;
  seconds: number;
  deaths: number;
  left: number;
}
export interface Played extends Outcome {
  seed: number;
}

export const outcomeOf = (run: Run): Outcome => ({ isCleared: isSuccess(run), seconds: Math.round(lengthOf(run)), deaths: deathsIn(run), left: run.mission ? 0 : run.left });

/** Runs of one place that a visitor sends. */
export interface Sent {
  version: string;
  map: number;
  farm: string | null;
  mode: Mode;
  teams: { team: Pick<Team, "members" | "consumables" | "blessings" | "stones" | "titles">; runs: Played[] }[];
}

/** What decides how a team plays. Names and notes do not, and nobody else has to read them. */
export function playing({ members, consumables, blessings, stones, titles }: Sent["teams"][number]["team"]) {
  const nameless = ({ name: _, ...plays }: Member) => plays;
  return { members: members.map(nameless), consumables: [...consumables].sort((a, b) => a - b), blessings: [...blessings].sort(), stones: [...stones].sort(), titles };
}
/** The same for two teams that play the same. Which hero of a class it is makes no difference. */
export function signOfTeam(team: Sent["teams"][number]["team"]): string {
  const { members, ...plays } = playing(team);
  return textOf({ ...plays, members: members.map(({ hero: _, ...it }) => it) });
}

/** What a list shows of a member. */
export type Bar = Pick<Member, "hero" | "profession" | "secondary" | "skills">;

/** What a team did in one place. */
export interface Placed {
  /** Of the team. */
  id: string;
  /** The player first. */
  members: Bar[];
  /** It uses consumables or summoning stones. */
  isHelped: boolean;
  /** Of a known team, or of one that somebody shares. */
  name: string | null;
  /** Who shares it, and where. */
  by: string | null;
  shared: string | null;
  result: Result;
  /** So many of its runs the server has played again, with the same end. */
  checked: number;
  /** The simulation has changed since then. */
  isEarlier: boolean;
  /** We have played all of its runs ourselves, before any visitor: scripts/measure. */
  isOurs?: true;
}

/** A team needs so many runs to be on a leaderboard, and the server has to play so many of them again. */
export const LEAST_RUNS = 5;
export const LEAST_CHECKED = 3;
export const isChecked = ({ checked }: Pick<Placed, "checked">) => checked >= LEAST_CHECKED;

/** A map, a mission or a farm, in one of the modes. */
export interface Place {
  map: number;
  farm: string | null;
  mode: Mode;
}
export interface PlaceRow extends Place {
  runs: number;
  teams: number;
  best: Placed | null;
}
/** The teams of one place, the best one first. */
export interface Board {
  placed: Placed[];
  /** Those that the server has not played again yet. */
  waiting: Placed[];
}

/** Where a browser can help: in one place, in all missions, or wherever it is needed most. */
export type HelpAt = Pick<Place, "map" | "mode"> | "missions" | null;
/** Runs for a browser that wants to help. */
export interface Work extends Place {
  jobs: { team: Team; seed: number }[];
}

/** What a leaderboard knows of a team, for the team finder. */
export interface Knowing {
  result: Result;
  /** The first seed that nobody has played. Whoever goes on there adds something new. */
  next: number;
}
export interface Found {
  /** Of the known teams, by their keys. */
  known: (Knowing & { key: string })[];
  others: (Knowing & Pick<Placed, "id" | "name" | "by"> & { team: unknown })[];
}
