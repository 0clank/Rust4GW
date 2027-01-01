// The ranking of the puzzle fights begins anew each month, at midnight UTC. All runs of a month are played in the same simulation, the one from
// its beginning, so that an update of the website cannot make anybody slower who has entered before.

import type { Game } from "../build-editor/numbers";
import { deathsIn, lengthOf, type Run } from "../build-editor/runs";
import type { Contest } from "../contest/contest";
import { wrongWith } from "../contest/rules";
import type { Outcome } from "../leaderboard/leaderboard";
import { mean } from "../measured/results";
import { beatenAfter, botOf, PUZZLES, SEEDS, type Puzzle } from "./puzzles";

/** Before it nothing was played. */
const FIRST = "2027-01";

/** "2027-01" */
export const monthOf = (now: number) => new Date(now).toISOString().slice(0, 7);
export function timesOf(month: string): { opens: number; closes: number } {
  const [year, number] = month.split("-").map(Number) as [number, number];
  return { opens: Date.UTC(year, number - 1), closes: Date.UTC(year, number) };
}
export const monthBefore = (month: string) => monthOf(timesOf(month).opens - 1);

export const puzzlesIn = (month: string): readonly Puzzle[] => PUZZLES.filter((it) => (it.since ?? FIRST) <= month);

/** How a team did in all runs. */
export interface Score {
  won: number;
  /** On average until the boss was dead, of the runs that were won. */
  seconds: number;
  /** On average. */
  deaths: number;
}

export function scoreOf(runs: readonly Outcome[]): Score {
  const won = runs.filter((it) => it.isCleared);
  return { won: won.length, seconds: mean(won.map((it) => it.seconds)), deaths: mean(runs.map((it) => it.deaths)) };
}
export const isSolved = ({ won }: Pick<Score, "won">) => won === SEEDS.length;
/** Below 0 if the first one is better: more runs won, then faster, then fewer deaths. */
export const byScore = (a: Score, b: Score) => b.won - a.won || a.seconds - b.seconds || a.deaths - b.deaths;

export function outcomeOf(puzzle: Puzzle, run: Run): Outcome {
  const beaten = beatenAfter(puzzle, run);
  return { isCleared: beaten !== null, seconds: Math.round(beaten ?? lengthOf(run)), deaths: deathsIn(run), left: beaten === null ? 1 : 0 };
}

/** The name of the simulation that is kept for a month. */
export const frozenOf = (month: string) => `puzzles-${month}`;
export const KIND = "puzzle";
export const idOf = ({ slug }: Pick<Puzzle, "slug">, month: string) => `${KIND}/${month}/${slug}`;

export function contestOf(puzzle: Puzzle, month: string): Contest {
  const { opens, closes } = timesOf(month);
  return {
    id: idOf(puzzle, month),
    map: puzzle.map,
    farm: null,
    mode: puzzle.mode,
    seeds: SEEDS,
    bot: botOf(puzzle),
    options: [],
    frozen: frozenOf(month),
    opensAt: opens,
    closesAt: closes,
    why: (game: Game, team) => wrongWith(game, team, puzzle.rules).join(". ") || null,
    outcomeOf: (run) => outcomeOf(puzzle, run),
    better: (a, b) => byScore(scoreOf(a), scoreOf(b)),
    checked: Infinity,
    // Two can find the same team by themselves, and then the one who was first is above the other one
    isOneOfEach: false,
  };
}

/** `null` if there is no such puzzle in that month. */
export function contestWithId(id: string): Contest | null {
  const [kind, month = "", slug] = id.split("/");
  const puzzle = kind === KIND && /^\d{4}-(0[1-9]|1[0-2])$/.test(month) && month >= FIRST ? puzzlesIn(month).find((it) => it.slug === slug) : undefined;
  return puzzle && id === idOf(puzzle, month) ? contestOf(puzzle, month) : null;
}
