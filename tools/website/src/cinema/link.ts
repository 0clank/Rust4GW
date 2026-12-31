// A film is only a link: the team and the chance of one run. Whoever opens it plays the run again in their own browser, so the server has
// nothing to keep and nothing to calculate.

import { linkTo, readLink } from "../build-editor/link";
import type { Game } from "../build-editor/numbers";
import { HIGHEST_SEED, lengthOf, MOST_RUNS, type Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";

/** A run to watch. */
export interface Wanted {
  team: Team;
  seed: number;
  /** Seconds that it took when the link was made. `null` if nobody has played it yet. */
  took: number | null;
}

const secondsOf = (run: Run) => Math.round(lengthOf(run));

/** The numbers after the team are called as in the links of the build editor, so that one can be made of the other by hand. */
export const linkToFilm = async (game: Game, team: Team, seed: number, run?: Run): Promise<string> =>
  `/cinema${await linkTo(game, { team, simulation: { runs: 1, seed } })}${run ? `&took=${secondsOf(run)}` : ""}`;

/** `null` if this is no link to a film, and "broken" if it cannot be read. */
export async function readFilmLink(game: Game, hash: string): Promise<Wanted | "broken" | null> {
  const shared = await readLink(game, hash);
  if (shared === null || shared === "broken") return shared;
  const parts = new URLSearchParams(hash.replace(/^#/, ""));
  const numberOf = (name: string) => (/^\d{1,9}$/.test(parts.get(name) ?? "") ? Number(parts.get(name)) : null);
  // The chance is of the first run, and the last one of a simulation can be above the highest that one can choose
  const seed = Math.min(numberOf("chance") ?? 1, HIGHEST_SEED + MOST_RUNS);
  return { team: shared.team, seed, took: numberOf("took") };
}

/** The same team and chance always play the same run, until something in the simulation changes. */
export const isSameRun = ({ took }: Wanted, run: Run) => took === null || took === secondsOf(run);
