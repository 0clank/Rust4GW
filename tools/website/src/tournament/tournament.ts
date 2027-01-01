// What the pages and the server both know of the weekly tournament: who wins, and who plays against whom.

import type { Contest, Mine, Ranked } from "../contest/contest";
import { wrongWith, type Rule } from "../contest/rules";
import type { Game as Played } from "../contest/stored";
import type { Mode } from "../build-editor/team";
import { outcomeOf, type Outcome } from "../leaderboard/leaderboard";
import { costOfOutcome, mean } from "../measured/results";
import { FINALISTS, timesOf, type Round } from "./week";

/** Each team plays so many runs to enter. */
export const RUNS = 10;
/** Whoever wins so many runs of a duel wins it. */
export const WINS = 2;

/** What a run counts, in seconds: how long it took, a minute for each death, and much more if it was lost. The lower the better. */
export const timeOf = (runs: readonly Outcome[]): number => mean(runs.map(costOfOutcome));

/** One week, as the database has it. */
export interface Week {
  week: string;
  map: number;
  mode: Mode;
  seeds: readonly number[];
}

export const idOfWeek = (week: string) => `tournament/${week}`;
export const frozenOf = (week: string) => `tournament-${week}`;

/** They would make every team better, and nobody wants to eat all of them for each run. */
export const RULES: readonly Rule[] = [{ is: "no_consumables" }];

export function contestOf({ week, map, mode, seeds }: Week): Contest {
  const { opens, closes } = timesOf(week);
  return {
    id: idOfWeek(week),
    map,
    farm: null,
    mode,
    seeds,
    bot: null,
    options: [],
    frozen: frozenOf(week),
    opensAt: opens,
    closesAt: closes,
    why: (game, team) => wrongWith(game, team, RULES)[0] ?? null,
    outcomeOf,
    better: (a, b) => timeOf(a) - timeOf(b),
    checked: FINALISTS,
    isOneOfEach: true,
  };
}

/** Who plays against whom first, by their ranks from 0. The two best can only meet in the final, and without enough teams the best ones have a free pass. */
export function firstPairs(teams: number): { round: Round; pairs: [one: number | null, other: number | null][] } | null {
  if (teams < 1) return null;
  const round: Round = teams > 4 ? 8 : teams > 2 ? 4 : 2;
  const order = { 8: [[0, 7], [3, 4], [1, 6], [2, 5]], 4: [[0, 3], [1, 2]], 2: [[0, 1]] }[round];
  const there = (rank: number) => (rank < teams ? rank : null);
  return { round, pairs: order.map(([one, other]) => [there(one!), there(other!)]) };
}

/** 1 or 2, and `null` for a draw. */
export function winnerOfGame({ one, other }: Pick<Played, "one" | "other">): 1 | 2 | null {
  const [a, b] = [costOfOutcome(one), costOfOutcome(other)];
  return a === b ? null : a < b ? 1 : 2;
}

/** So many games each of them has won. */
export function scoreOf(games: readonly Pick<Played, "one" | "other">[]): [one: number, other: number] {
  const won = games.map(winnerOfGame);
  return [won.filter((it) => it === 1).length, won.filter((it) => it === 2).length];
}

/** Who has won the duel, or `null` if they have to go on. After too many draws it is the first one, who was better before the finals. */
export function winnerOf(games: readonly Pick<Played, "one" | "other">[]): 1 | 2 | null {
  const [one, other] = scoreOf(games);
  if (one >= WINS) return 1;
  if (other >= WINS) return 2;
  if (games.length < 2 * WINS - 1) return null;
  return other > one ? 2 : 1;
}

/** A team of the finals. Now everybody can see what it is made of. */
export interface Finalist extends Pick<Ranked, "id" | "name" | "by" | "classes"> {
  /** Before the finals, from 1. */
  rank: number;
}

export interface Duel {
  round: Round;
  number: number;
  /** `null` if nobody is there, or if they have deleted their account. */
  one: Finalist | null;
  other: Finalist | null;
  /** Empty until they can be seen. */
  games: Played[];
  winner: 1 | 2 | null;
  /** The time has come to show it, but the server is still playing. */
  isLate: boolean;
}

export interface Champion {
  week: string;
  map: number;
  mode: Mode;
  /** Of the team. Nobody if no one has entered. */
  name: string | null;
  by: string | null;
}

/** All that the page shows of one week. */
export interface Tournament extends Week {
  /** Whether its simulation is still there. It is only kept for some weeks. */
  isPlayable: boolean;
  teams: Ranked[];
  duels: Duel[];
  mine: Mine | null;
}

export interface TournamentPage {
  /** `null` if there was none in this week. */
  shown: Tournament | null;
  /** Those that are over, the newest first. */
  champions: Champion[];
}
