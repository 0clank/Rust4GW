// Several teams together in one list, such as "Vanquish all of Cantha" or "Cheap teams for beginners".

import type { Mode } from "../build-editor/team";
import type { Result } from "../measured/results";

export const MOST_COLLECTION_NAME = 80;
export const MOST_COLLECTION_NOTE = 2_000;
export const MOST_TEAM_NOTE = 300;
/** So many teams can be in one. Tyria, Cantha and Elona have 136 maps to vanquish together with the far north. */
export const MOST_TEAMS_IN = 150;

/** Where a team is from that somebody puts into a collection: one that is shared, or one of a leaderboard. */
export type Source = { shared: string } | { tested: string; map: number; farm: string | null; mode: Mode };

export interface TeamIn {
  /** Of its line in the collection. */
  id: string;
  name: string;
  /** Who shares it. `null` for one of a leaderboard, and for ours. */
  by: string | null;
  /** Its address among the shared teams. */
  shared: string | null;
  /** What the leaderboards call it. */
  tested: string | null;
  /** The page about it, if it is neither of these. */
  link: string | null;
  map: number;
  farm: string | null;
  mode: Mode;
  /** Of all members, the player first. */
  classes: string[];
  stars: number | null;
  ratings: number;
  /** What it did on this map. Only ours say it. */
  result: Pick<Result, "runs" | "cleared" | "seconds"> | null;
  note: string;
}

/** A row of the list. */
export interface CollectionRow {
  id: string;
  name: string;
  /** `null` is one of ours. */
  by: string | null;
  isMine: boolean;
  teams: number;
  /** The maps, modes and classes of the player that are in it, each once. */
  maps: number[];
  modes: Mode[];
  classes: string[];
  /** So many people want to find it again. */
  saved: number;
  isSaved: boolean;
  /** Milliseconds since 1970, or `null` for ours, which change with the leaderboards. */
  changedAt: number | null;
}

export interface Collection extends Omit<CollectionRow, "teams" | "maps" | "modes" | "classes"> {
  note: string;
  isHidden: boolean;
  teams: TeamIn[];
  /** Maps that belong into one of ours, but have no team that clears them yet. */
  missing: string[];
}

/** One of one's own, for the window that puts a team into it. */
export interface OwnCollection {
  id: string;
  name: string;
  teams: number;
  /** The line of this team in it, or `null` if it is not in it. */
  has: string | null;
}
