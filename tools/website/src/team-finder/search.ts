// Looks for the best team: first all of them with a few runs, then the better ones with more, and after that it tries changes.

import type { Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { better, costOf, isSurelyLower, joined, mean, NOTHING, resultOf, type Result } from "../measured/results";
import { signOf, type Change } from "./change";
import { hashOf } from "./hash";

export interface Entry {
  key: string;
  name: string;
  team: Team;
  /** What was measured beforehand. */
  known: Result;
  /** What it did with another player. It says whom to look at first, and does not count. */
  hint: Result;
  /** What this browser played. */
  own: Result;
  /** The seed of its first own run, if others have played those before it. */
  first?: number;
  /** Of each own run: results.ts. */
  costs: number[];
  /** What is different from the known team that it was. */
  changes: string[];
  /** One of the build editor, and whether it is saved there or only open. */
  yours?: "saved" | "open";
}

export interface Job {
  key: string;
  team: Team;
  seed: number;
}
export type Play = (jobs: Job[], hear: (job: Job, run: Run) => void, signal: AbortSignal) => Promise<void>;

export const ROUNDS = [
  { teams: Number.POSITIVE_INFINITY, runs: 3 },
  { teams: 24, runs: 10 },
  { teams: 5, runs: 50 },
];

/** One's own teams play this often, however they do. */
export const RUNS_OF_YOURS = 10;

/** Other ones than those that were measured, so that no run counts twice. */
export const FIRST_SEED = 1_001;

export const totalOf = ({ known, own }: Entry): Result => joined(known, own);
export const withRun = (entry: Entry, run: Run): Entry => ({ ...entry, own: joined(entry.own, resultOf(run)), costs: [...entry.costs, costOf(run)] });

/** The best one first, and those that never played last. */
export const ranked = (all: readonly Entry[]): Entry[] =>
  [...all]
    .map((entry) => ({ entry, total: totalOf(entry) }))
    .sort((a, b) => Number(b.total.runs > 0) - Number(a.total.runs > 0) || better(a.total, b.total) || better(a.entry.hint, b.entry.hint) || a.entry.key.localeCompare(b.entry.key))
    .map((it) => it.entry);

/** So many runs of each. If somebody stops it, all of them have played about as often. */
export function jobsFor(entries: readonly Entry[], runsOf: (entry: Entry) => number): Job[] {
  return entries
    .flatMap((entry) => {
      const { key, team, own, first = FIRST_SEED } = entry;
      return Array.from({ length: Math.max(0, runsOf(entry)) }, (_, at) => ({ key, team, seed: first + own.runs + at }));
    })
    .sort((a, b) => a.seed - b.seed);
}

/** What is left to play in a round. */
export const leftIn = (round: (typeof ROUNDS)[number], entries: readonly Entry[]) =>
  jobsFor(ranked(entries).slice(0, round.teams), (it) => round.runs - totalOf(it).runs);

/** What is left to play of one's own teams. */
export const leftOfYours = (entries: readonly Entry[]) => jobsFor(entries.filter((it) => it.yours), (it) => RUNS_OF_YOURS - totalOf(it).runs);

/** About how many runs are left in all rounds. Which teams are in the later ones only comes out on the way. */
export const leftInAll = (entries: readonly Entry[]) =>
  ranked(entries).reduce((sum, it, at) => {
    const wanted = Math.max(...ROUNDS.filter((round) => at < round.teams).map((round) => round.runs), it.yours ? RUNS_OF_YOURS : 0);
    return sum + Math.max(0, wanted - totalOf(it).runs);
  }, 0);

type Hear = (job: Job, run: Run) => void;

/** Only one's own teams. */
export async function tryYours(read: () => Entry[], play: Play, hear: Hear, signal: AbortSignal): Promise<void> {
  signal.throwIfAborted();
  const jobs = leftOfYours(read());
  if (jobs.length > 0) await play(jobs, hear, signal);
}

/** One's own teams first, and then the rounds. `read` gives the entries as they are now, with all runs that `hear` was told. */
export async function tryAll(read: () => Entry[], play: Play, hear: Hear, signal: AbortSignal): Promise<void> {
  await tryYours(read, play, hear, signal);
  for (const round of ROUNDS) {
    signal.throwIfAborted();
    const jobs = leftIn(round, read());
    if (jobs.length > 0) await play(jobs, hear, signal);
  }
}

/** Runs of a change before it is dropped or goes on, and before it can win. */
const FIRST_LOOK = 3;
const SECOND_LOOK = 10;
/** The best one has more, because everything is compared with it. */
const OF_THE_BEST = 20;
/** So often in a row nothing new came out. */
const GIVE_UP = 500;

export interface Trying {
  words: string[];
  tried: number;
}

export async function tryChanges(
  first: Entry,
  { change, play, hear, tell, found, atOnce }: {
    change: (team: Team) => Change | null;
    play: Play;
    /** Of the best team. Runs of changes are only told once one of them has won. */
    hear: Hear;
    tell: (now: Trying) => void;
    found: (entry: Entry) => void;
    atOnce: number;
  },
  signal: AbortSignal,
): Promise<void> {
  let best = first;
  let tried = 0;
  const seen = new Set([signOf(best.team)]);
  const playMore = async (entries: Entry[], runs: number, heard?: Hear) => {
    const all = new Map(entries.map((it) => [it.key, it]));
    const jobs = jobsFor(entries, (it) => runs - it.own.runs);
    if (jobs.length === 0) return entries;
    await play(
      jobs,
      (job, run) => {
        all.set(job.key, withRun(all.get(job.key)!, run));
        heard?.(job, run);
      },
      signal,
    );
    return [...all.values()];
  };
  const next = (): Change[] => {
    const changes: Change[] = [];
    for (let failed = 0; changes.length < atOnce && failed < GIVE_UP; failed++) {
      const one = change(best.team);
      if (!one || seen.has(signOf(one.team))) continue;
      seen.add(signOf(one.team));
      changes.push(one);
    }
    return changes;
  };

  for (;;) {
    signal.throwIfAborted();
    [best] = (await playMore([best], OF_THE_BEST, hear)) as [Entry];
    const changes = next();
    if (changes.length === 0) return;
    tell({ words: changes.map((it) => it.words), tried });
    const now = mean(best.costs);
    let entries = changes.map(({ team, words }): Entry => {
      const all = [...best.changes, words];
      const name = `${first.name}${first.changes.length > 0 ? "" : ", changed"}`;
      return { key: `${first.key.split("~")[0]}~${hashOf(signOf(team))}`, name, team: { ...team, name }, known: NOTHING, hint: NOTHING, own: NOTHING, costs: [], changes: all };
    });
    entries = (await playMore(entries, FIRST_LOOK)).filter((it) => mean(it.costs) < now);
    entries = (await playMore(entries, SECOND_LOOK)).filter((it) => isSurelyLower(it.costs, best.costs));
    tried += changes.length;
    const [winner] = entries.sort((a, b) => mean(a.costs) - mean(b.costs));
    if (!winner) continue;
    best = winner;
    found(best);
  }
}
