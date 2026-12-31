// Where a team goes next: of all places that somebody has left, the one that it clears most easily.

import type { GameMap } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import type { Mode, Team } from "../build-editor/team";
import { mostOn, shrunk, smaller, type Candidate, type PlayerBuild, type Worth } from "../measured/known";
import type { MeasuredPlace } from "../measured/measured";
import { chance, joined, NOTHING, type Result } from "../measured/results";
import type { Kept } from "../measured/sums";
import { slugOf } from "../site/data";
import { ranked, type Field } from "../leaderboard/overall";
import type { OwnBuild } from "../team-finder/build";
import { hashOf } from "../team-finder/hash";
import type { Have } from "../team-finder/have";
import type { Known } from "../team-finder/known";
import { totalOf, type Entry } from "../team-finder/search";
import type { Played } from "../team-finder/store";
import { entriesOf, type YourTeam } from "../team-finder/teams";
import type { Goal } from "./goals";

/** The team that goes: one of the build editor, or a known one by its key. */
export type Goes = { yours: YourTeam } | { known: string };

/** A place that the simulation can play. */
export interface Spot {
  goal: Goal;
  place: GameMap;
  mode: Mode;
  /** The known teams in the size that can go there. */
  teams: Candidate[];
  /** What we have measured there. Nothing if nobody has done that yet. */
  measured: MeasuredPlace | null;
}

/** What a team does in one of the places that are left. */
export interface Option {
  spot: Spot;
  /** Nothing if the team cannot go there. */
  entry: Entry | null;
  /** Why not. */
  why: string;
  /** What to expect as long as it has not played there: what it did with another player, or what all known teams did together. */
  before: Result;
  isOfOthers: boolean;
}

/**
 * Which goals can be played, and which not: because nobody has recorded their foes, or only those of a part. Who records a vanquish does it in hard mode, so
 * foes of normal mode are only what somebody met there: 58 of the 288 of Verdant Cascades. https://wiki.guildwars.com/wiki/Verdant_Cascades
 */
export function playable(game: Game, goals: readonly Goal[], mode: Mode): { places: { goal: Goal; place: GameMap }[]; partly: Goal[]; unknown: Goal[] } {
  const all = new Map(game.facts.maps.filter((it) => !it.farm && it.modes[mode].foes.length > 0).map((it) => [it.id, it]));
  const placeOf = (it: Goal) => all.get(it.map.id);
  const isWhole = (it: GameMap) => !it.onlyPart && (it.isMission || !it.modes[mode].isSeenInOther);
  return {
    places: goals.flatMap((goal) => {
      const place = placeOf(goal);
      return place && isWhole(place) ? [{ goal, place }] : [];
    }),
    partly: goals.filter((it) => {
      const place = placeOf(it);
      return place && !isWhole(place);
    }),
    unknown: goals.filter((it) => !placeOf(it)),
  };
}

/** How the results of a place are called in the shelf of the team finder, so that its runs count here, and those from here count there. */
export const shelfOf = ({ goal, mode }: Pick<Spot, "goal" | "mode">) => `${goal.map.slug} ${mode}`;

const nameOfWhole = ({ key, from }: Pick<Candidate, "key" | "from">) => from?.key ?? key;

/** The keys of the known teams, the best one of all places first. */
export function bestKnown(spots: readonly Spot[], field: Field): string[] {
  const maps = spots.flatMap(({ place, measured }) => (measured ? [{ map: place.id, results: new Map(measured.teams.map((it) => [nameOfWhole(it), it])) }] : []));
  return ranked(maps, field).scores.map((it) => it.id);
}

/** What each member did in some runs, on average. */
export function worthOf(runs: readonly Kept[]): Worth[] {
  const members = runs[0]?.members ?? [];
  const mean = (at: number, of: keyof Worth) => runs.reduce((sum, it) => sum + (it.members[at]?.[of] ?? 0), 0) / runs.length;
  return members.map((_, at) => ({ damage: mean(at, "damage"), healing: mean(at, "healing") }));
}

/** Stands for a team of the build editor, whatever it is called. */
export const signOfTeam = ({ members, consumables, blessings, stones, titles }: Team) => hashOf(JSON.stringify([members, consumables, blessings, stones, titles]));

/** Where fewer can go, those go who did the most in the runs before. Without such runs it is the first ones. */
export function sized(team: Team, most: number, worth: readonly Worth[] | null): Team {
  if (team.members.length <= most) return team;
  const whole = { key: slugOf(team.name), team };
  const has = worth?.length === team.members.length;
  return (has ? smaller(whole, most, [...worth]) : shrunk(whole, Array.from({ length: most }, (_, at) => at))).team;
}

export interface About {
  known: Known;
  goes: Goes;
  have: Have;
  mine: ReadonlySet<string>;
  players: readonly PlayerBuild[];
  /** What one plays in every known team. */
  build: OwnBuild | null;
  worth: readonly Worth[] | null;
}

export function optionOf({ known, goes, have, mine, players, build, worth }: About, spot: Spot, played: Played): Option {
  const { place, mode, measured, teams } = spot;
  const yours = "yours" in goes ? [{ ...goes.yours, team: sized(goes.yours.team, mostOn(place), worth) }] : [];
  const own = "known" in goes ? teams.filter((it) => nameOfWhole(it) === goes.known) : [];
  const { entries, leftOut } = entriesOf(known, own, players, { have, mine, measured, played, build, yours, place, mode });
  // Those with changes are from the team finder, and are other teams
  const entry = entries.find((it) => it.changes.length === 0 && Boolean(it.yours) === yours.length > 0) ?? null;
  const isOfOthers = !entry || entry.hint.runs === 0;
  const before = isOfOthers ? (measured?.teams ?? []).reduce<Result>(joined, NOTHING) : entry.hint;
  return { spot, entry, why: entry ? "" : (leftOut[0]?.why ?? "this team cannot go there"), before, isOfOthers };
}

/** Nothing if it has not played there. */
export const resultIn = ({ entry }: Option): Result | null => {
  const total = entry && totalOf(entry);
  return total && total.runs > 0 ? total : null;
};

/** A lost run is as bad as so many deaths. */
const LOST = 10;
/** How hard it was, in deaths for each run. Not how long it took, and a few good runs count nearly as much as many. */
export const troubleOf = (result: Result) => result.deaths + LOST * (1 - chance(result));

/** The place with the least trouble first. Then those where the team has not played yet, by what other teams did there. */
export function inOrder(all: readonly Option[]): Option[] {
  const first = (is: (it: Option) => boolean) => (a: Option, b: Option) => Number(is(b)) - Number(is(a));
  const canGo = first((it) => it.entry !== null);
  const hasPlayed = first((it) => resultIn(it) !== null);
  const isKnown = first((it) => (resultIn(it) ?? it.before).runs > 0);
  const byResult = (one: Option, other: Option) => {
    const [a, b] = [resultIn(one) ?? one.before, resultIn(other) ?? other.before];
    return troubleOf(a) - troubleOf(b) || a.left - b.left || (a.seconds ?? 0) - (b.seconds ?? 0);
  };
  return [...all].sort((a, b) => canGo(a, b) || hasPlayed(a, b) || isKnown(a, b) || byResult(a, b) || a.spot.goal.name.localeCompare(b.spot.goal.name));
}

/** First a few runs everywhere, and then more where the team did best. */
export const ROUNDS = [
  { places: Number.POSITIVE_INFINITY, runs: 3 },
  { places: 5, runs: 10 },
];

/** So many runs are missing in a place. */
export const missingIn = ({ entry }: Option, runs: number) => (entry ? Math.max(0, runs - totalOf(entry).runs) : 0);

/** About how many runs are left. Which places are in the later rounds only comes out on the way. */
export const leftToPlay = (all: readonly Option[]): number =>
  inOrder(all).reduce((sum, it, at) => sum + missingIn(it, Math.max(...ROUNDS.filter((round) => at < round.places).map((round) => round.runs))), 0);
