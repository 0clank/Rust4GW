// What the pages and the server both know of the weekly tournament: who wins, and who plays against whom.

import type { Contest, Mine, Ranked, Setting } from "../contest/contest";
import { wrongWith, type Rule } from "../contest/rules";
import type { Game as Played } from "../contest/stored";
import type { Mode } from "../build-editor/team";
import { outcomeOf, type Outcome } from "../leaderboard/leaderboard";
import { costOfOutcome, mean } from "../measured/results";
import { FINALISTS, isRound, isWeek, timesOf, type Round } from "./week";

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

/** What can be watched of the last week. */
export interface Finals extends Week {
  /** Only those that are over, the first round first. */
  duels: Duel[];
}

/** One game of a duel. Both of these count from 0. */
export interface WhichRace {
  week: string;
  round: Round;
  duel: number;
  game: number;
}

/** One of the two who play against each other. */
export interface Runner {
  /** As the build editor reads it, with its name. */
  team: unknown;
  /** What the simulation is told about it. */
  party: object;
  /** Who has entered it. */
  by: string;
}

/** All that a browser needs to play one game of a duel again. */
export interface Race {
  setting: Setting;
  seed: number;
  /** How many games each of them had won before. */
  before: [one: number, other: number];
  /** No other game comes after it. */
  isLast: boolean;
  one: Runner;
  other: Runner;
}

/** In the cinema, both teams beside each other. */
export const linkToRace = ({ week, round, duel, game }: WhichRace) => `/cinema#tournament=${week}&round=${round}&duel=${duel}&game=${game}`;

/** `null` if this is no link to one. */
export function readRaceLink(hash: string): WhichRace | null {
  const parts = new URLSearchParams(hash.replace(/^#/, ""));
  const week = parts.get("tournament");
  const numbers = ["round", "duel", "game"].map((it) => (/^\d$/.test(parts.get(it) ?? "") ? Number(parts.get(it)) : NaN));
  const [round, duel, game] = numbers as [number, number, number];
  return week !== null && isWeek(week) && isRound(round) && !Number.isNaN(duel + game) ? { week, round, duel, game } : null;
}
