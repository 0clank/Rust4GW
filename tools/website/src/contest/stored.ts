// What the database keeps of contests as JSON.

import type { Outcome, Played } from "../leaderboard/leaderboard";

/** A run of an entry. */
export interface Checkable extends Played {
  /** The server has played it as well, and it ended like this. */
  isChecked: boolean;
}

/** One run of a duel: both teams with the same chance. */
export interface Game {
  seed: number;
  one: Outcome;
  other: Outcome;
}
