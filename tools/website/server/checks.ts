// Plays the best runs of visitors again, one at a time and beside everything else, because anybody can send whatever they like.

import type { Game } from "../src/build-editor/numbers.ts";
import type { Team } from "../src/build-editor/team.ts";
import { LEAST_CHECKED, LEAST_RUNS, outcomeOf, type Outcome } from "../src/leaderboard/leaderboard.ts";
import { better } from "../src/measured/results.ts";
import { addOwn, byPlace, carryOver, confirm, isSame, runsOf, sums, teamIn, testedTeam, whole, type RunRow, type Sum } from "./leaderboard.ts";
import type { Store } from "./store/open.ts";

/** Plays one run, and throws if that does not work. */
export type PlayAgain = (team: Team, seed: number) => Promise<Parameters<typeof outcomeOf>[0]>;

/** So many of the best teams of each place are checked. */
const CHECKED_TEAMS = 10;
/** The very best ones a little more, because they are worth the most to whoever invents runs. */
const TOP_TEAMS = 3;
const CHECKED_OF_TOP = 6;
/** So many runs have to end the same in a new version of the simulation for all others to be still right. */
const CARRIED = 2;

export interface Check {
  sum: Sum;
  /** Of an earlier version, to see whether anything has changed for this team. */
  isOld: boolean;
}

/** What is worth to be played again, the most important first. The `wanted` teams are wherever they have played, because all of it counts for them. */
export async function checksIn(store: Store, version: string, wanted: ReadonlySet<string> = new Set()): Promise<Check[]> {
  const all: (Check & { order: number })[] = [];
  const kinds = [...byPlace(await sums(store)).values()].flatMap((it) => [whole(it), it.filter((one) => one.isBare && wanted.has(one.teamId))]);
  for (const own of kinds) {
    const now = own.filter((it) => it.version === version);
    const enough = (it: Sum) => it.result.runs >= LEAST_RUNS;
    const isWorth = (it: Sum, rank: number) => rank < CHECKED_TEAMS || wanted.has(it.teamId);
    const best = now.filter(enough).sort((a, b) => better(a.result, b.result)).filter(isWorth);
    best.forEach((sum, rank) => {
      const wanted = Math.min(sum.result.runs, rank < TOP_TEAMS ? CHECKED_OF_TOP : LEAST_CHECKED);
      if (sum.checked < wanted) all.push({ sum, isOld: false, order: (sum.checked < LEAST_CHECKED ? 0 : 1_000) + rank });
    });
    const known = new Set(now.map((it) => it.teamId));
    const before = own.filter((it) => it.version !== version && !known.has(it.teamId) && enough(it) && it.checked >= LEAST_CHECKED);
    before.sort((a, b) => better(a.result, b.result) || b.at.getTime() - a.at.getTime());
    const newest = [...Map.groupBy(before, (it) => it.teamId).values()].map(([first]) => first!);
    newest.filter(isWorth).forEach((sum, rank) => all.push({ sum, isOld: true, order: 500 + rank }));
  }
  return all.sort((a, b) => a.order - b.order);
}

export type Checked = "same" | "different" | "failed" | "nothing";

const teamOf = (game: Game, { place, mode }: Sum, content: unknown): Team | null => {
  const farm = game.facts.maps.find((it) => it.farm && it.name === place);
  return teamIn(game, { map: farm?.id ?? Number(place), farm: farm ? place : null, mode }, content);
};

/** Does one of them. */
export async function check(store: Store, game: Game, version: string, { sum, isOld }: Check, play: PlayAgain, random: () => number = Math.random): Promise<Checked> {
  const rows = await runsOf(store, sum);
  const team = teamOf(game, sum, await testedTeam(store, sum.teamId));
  if (!team) return "nothing";
  const again = async ({ seed }: RunRow): Promise<Outcome | null> => play(team, seed).then(outcomeOf, (error: unknown) => (console.error(`${sum.teamId} on ${sum.place} cannot be checked:`, error), null));
  if (!isOld) {
    const open = rows.filter((it) => !it.isChecked);
    const row = open[Math.floor(random() * open.length)];
    if (!row) return "nothing";
    const outcome = await again(row);
    if (!outcome) return "failed";
    return (await confirm(store, row, outcome)) ? "same" : "different";
  }
  const first = rows.slice(0, CARRIED);
  const outcomes: Outcome[] = [];
  for (const row of first) {
    const outcome = await again(row);
    if (!outcome) return "failed";
    outcomes.push(outcome);
    if (!isSame(row, outcome)) break;
  }
  if (outcomes.length === first.length && first.every((row, at) => isSame(row, outcomes[at]!))) {
    await carryOver(store, sum, version);
    return "same";
  }
  // It is another simulation for this team. These are its first runs there, so that nobody asks again
  await addOwn(store, sum, version, first.slice(0, outcomes.length).map(({ seed }, at) => ({ seed, ...outcomes[at]! })));
  return "nothing";
}
