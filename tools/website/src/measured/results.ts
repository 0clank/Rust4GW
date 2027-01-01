// What the runs of a team come to, and which team is better.

import { deathsIn, isSuccess, lengthOf, type Run } from "../build-editor/runs";
import { outcomeOf, type Outcome } from "../leaderboard/leaderboard";
import type { MeasuredTeam } from "./measured";

export type Result = Pick<MeasuredTeam, "runs" | "cleared" | "deaths" | "seconds" | "left">;

export const NOTHING: Result = { runs: 0, cleared: 0, deaths: 0, seconds: null, left: 0 };

export const resultOf = (run: Run): Result => {
  const isCleared = isSuccess(run);
  return { runs: 1, cleared: isCleared ? 1 : 0, deaths: deathsIn(run), seconds: isCleared ? lengthOf(run) : null, left: run.mission ? 0 : run.left };
};

/** Both together. All but the first two numbers are averages, and the time is that of the runs that cleared the map. */
export function joined(a: Result, b: Result): Result {
  const runs = a.runs + b.runs;
  const cleared = a.cleared + b.cleared;
  const mean = (of: "deaths" | "left") => (runs === 0 ? 0 : (a[of] * a.runs + b[of] * b.runs) / runs);
  const seconds = (a.seconds ?? 0) * a.cleared + (b.seconds ?? 0) * b.cleared;
  return { runs, cleared, deaths: mean("deaths"), seconds: cleared === 0 ? null : seconds / cleared, left: mean("left") };
}

/** How sure it is that the next run clears the map. */
// Laplace's rule: https://en.wikipedia.org/wiki/Rule_of_succession
export const chance = ({ cleared, runs }: Result) => (cleared + 1) / (runs + 2);

/** Whoever nearly always clears the map comes first, and of those the ones with fewer deaths. One lucky run counts less than ten good ones. */
export const better = (a: Result, b: Result) => chance(b) - chance(a) || a.left - b.left || a.deaths - b.deaths || (a.seconds ?? 0) - (b.seconds ?? 0);

/** One number for a run, to compare teams that all clear the map: its seconds, and more for whoever died and for foes that are left. */
const FOR_A_DEATH = 60;
const FOR_A_FOE = 30;
const FOR_FAILING = 1_800;
export const costOfOutcome = ({ isCleared, seconds, deaths, left }: Outcome) => seconds + deaths * FOR_A_DEATH + (isCleared ? 0 : FOR_FAILING + left * FOR_A_FOE);
export const costOf = (run: Run) => costOfOutcome(outcomeOf(run));

/** The same for the runs of a team together. Nobody knows how long the failed ones took, so they count as `usual`. */
export function costOfAll({ runs, cleared, deaths, seconds, left }: Result, usual: number, { death, failing } = { death: FOR_A_DEATH, failing: FOR_FAILING }): number {
  const rate = cleared / Math.max(1, runs);
  return rate * (seconds ?? 0) + (1 - rate) * (usual + failing) + deaths * death + left * FOR_A_FOE;
}
/** Some missions are over in 2 minutes and others take 20, so there it goes by the usual time: about as much as the above is on a map. */
export const pricesOfMission = (usual: number) => ({ death: 0.05 * usual, failing: 1.5 * usual });

export const mean = (all: readonly number[]) => all.reduce((sum, it) => sum + it, 0) / Math.max(1, all.length);
const spread = (all: readonly number[]) => all.reduce((sum, it) => sum + (it - mean(all)) ** 2, 0) / Math.max(1, all.length - 1) / all.length;

/** Whether the costs `next` are so much lower than `now` that it is hardly by chance. */
// Welch's t-test: https://en.wikipedia.org/wiki/Welch%27s_t-test
const HARDLY = 1.7;
export const isSurelyLower = (next: readonly number[], now: readonly number[]) =>
  next.length > 1 && now.length > 1 && mean(now) - mean(next) > HARDLY * Math.sqrt(spread(next) + spread(now));
