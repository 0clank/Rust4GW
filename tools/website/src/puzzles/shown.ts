// What the pages of the puzzle fights get from the server: server/puzzles.ts

import type { Mine, Ranked } from "../contest/contest";
import type { Point } from "../site/board";
import type { MapOfQuest } from "../today/today";

export interface BossShown {
  /** Its page here. */
  slug: string;
  profession: string | null;
  level: number | null;
  /** The name of its picture in the wiki. */
  picture: string | null;
  skills: { name: string; profession: string | null; elite: boolean }[];
}

export interface PuzzleShown {
  slug: string;
  boss: BossShown;
  map: MapOfQuest;
  /** Where it stands. */
  at: Point;
  /** Where the other foes were recorded. */
  foes: Point[];
}

/** A puzzle among all others. */
export interface PuzzleLine extends PuzzleShown {
  /** So many take part this month. */
  teams: number;
  first: Ranked | null;
  /** Nothing for whoever does not take part. `rank` begins with 1. */
  mine: (Ranked & { rank: number }) | null;
}

export interface PuzzlesPage {
  /** "2027-01" */
  month: string;
  puzzles: PuzzleLine[];
}

/** What somebody has entered. Their own browser has the team. */
export type OwnEntry = Omit<Mine, "team">;

export interface PuzzlePage {
  month: string;
  shown: PuzzleShown;
  /** Whether the simulation of this month is there. The server makes it in the first minute of the month. */
  isPlayable: boolean;
  teams: Ranked[];
  mine: OwnEntry | null;
  /** The best ones of the month before. */
  before: { month: string; teams: Ranked[] };
}
