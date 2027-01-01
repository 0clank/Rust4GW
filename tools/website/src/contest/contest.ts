// What the weekly tournament and the puzzles have in common: everybody enters a team, and all teams play the same runs, in the simulation as it
// was when the contest began. The browser plays them, and the server plays those again that matter: server/contests.ts

import type { Run } from "../build-editor/runs";
import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import type { Outcome, Place, Played } from "../leaderboard/leaderboard";

/** What has to be known to play it. */
export interface Setting extends Place {
  /** Such as "tournament/2027-01-04". */
  id: string;
  /** Every team plays one run with each of them. */
  seeds: readonly number[];
  /** What plays instead of the usual bot: docs/bot-format.md */
  bot: object | null;
  /** More that the simulation is told. */
  options: readonly string[];
  /** The name of the simulation that is kept for it: server/frozen.ts. Several contests can have the same one. */
  frozen: string;
}

export interface Contest extends Setting {
  /** Milliseconds since 1970. */
  opensAt: number;
  closesAt: number;
  /** Why this team cannot take part. `null` if it can. */
  why: (game: Game, team: Team) => string | null;
  /** How a run ended, for this contest. */
  outcomeOf: (run: Run) => Outcome;
  /** Below 0 if the first one is better. If both are as good, whoever was first is. */
  better: (a: readonly Outcome[], b: readonly Outcome[]) => number;
  /** Of so many of the best teams, the server plays every run again. Of the others it plays some. */
  checked: number;
  /** Nobody can enter the team of somebody else. */
  isOneOfEach: boolean;
}

export const isOpen = ({ opensAt, closesAt }: Pick<Contest, "opensAt" | "closesAt">, now: number) => now >= opensAt && now < closesAt;

/** What a browser sends to enter. */
export interface Entering {
  contest: string;
  /** Of the simulation. */
  version: string;
  /** What the browser has played with. */
  team: Team;
  party: object;
  runs: Played[];
}

/** One line of a ranking. It never says what the team is made of, because otherwise everybody would copy the first one. */
export interface Ranked {
  id: string;
  /** Of the team. */
  name: string;
  /** Who has entered it. */
  by: string;
  isMine: boolean;
  /** The player first. */
  classes: string[];
  runs: Played[];
  /** So many of them the server has played again, with the same end. */
  checked: number;
  /** Milliseconds since 1970. */
  enteredAt: number;
}

/** What somebody has entered. */
export interface Mine extends Pick<Ranked, "id" | "name" | "runs" | "checked"> {
  /** As the build editor reads it. */
  team: unknown;
  /** One of its runs ended differently on the server, so it does not count. */
  isRefused: boolean;
}

/** What became of an entry: the one from before stays if it is better. */
export type Entered = "entered" | "kept";
