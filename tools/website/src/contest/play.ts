// Plays the runs of a contest in the browser, with the simulation that is kept for it.

import { playAll, playersHere } from "../build-editor/browser";
import { equip, orderIn } from "../build-editor/equipment";
import type { Game } from "../build-editor/numbers";
import type { Line, Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import type { Filmed } from "../cinema/film";
import type { Played } from "../leaderboard/leaderboard";
import type { Contest, Entering, Setting } from "./contest";
import { teamFor } from "./may";
import { asItKnows } from "./older";

interface Hearing {
  /** Each run as soon as it is over. */
  run: (run: Run) => void;
  /** Only if it was asked for. */
  film?: (film: Filmed) => void;
  /** How far it is: what it loads, and the foes that are left. */
  line?: (line: Line) => void;
}

/** Plays this party once with each of the seeds. The answer is the version of the simulation. Throws if a run cannot be played. */
export const playSeeds = (setting: Setting, party: object, seeds: readonly number[], hear: Hearing, signal: AbortSignal): Promise<string> =>
  asItKnows(party, (it) => playWith(setting, it, seeds, hear, signal));

async function playWith(setting: Setting, party: object, seeds: readonly number[], hear: Hearing, signal: AbortSignal): Promise<string> {
  hear.line?.({ is: "loading" });
  const { equipment, version } = await equip(setting.map, [party], signal, { bot: setting.bot ?? undefined, frozen: setting.frozen });
  if (version === null) throw new Error("The simulation has changed while it was loaded. Load the page again.");
  const film = hear.film ? ["--film"] : [];
  const orders = seeds.map((seed) => [...orderIn(setting, 0, seed), ...film]);
  let failed: string | null = null;
  const listen = (line: Line) => {
    if (line.is === "run") hear.run(line);
    else if (line.is === "film") hear.film?.(line);
    else if (line.is === "failed") failed = line.error;
    else hear.line?.(line);
  };
  await playAll({ players: playersHere(orders.length), orders, equipment }, listen, signal);
  if (failed !== null) throw new Error(failed);
  return version;
}

/** Plays all runs of a contest with a team. What comes out is what the server wants to know of somebody who enters. */
export async function playContest(
  game: Game,
  contest: Setting & Pick<Contest, "outcomeOf">,
  team: Team,
  hear: { played: (run: Played, whole: Run) => void; line?: (line: Line) => void },
  signal: AbortSignal,
): Promise<Entering> {
  const { id, seeds } = contest;
  const own = teamFor(contest, team);
  const party = game.partyFile(own);
  const runs: Played[] = [];
  const run = (it: Run) => {
    const played = { seed: it.seed, ...contest.outcomeOf(it) };
    runs.push(played);
    hear.played(played, it);
  };
  const version = await playSeeds(contest, party, seeds, { run, ...(hear.line ? { line: hear.line } : {}) }, signal);
  return { contest: id, version, team: own, party, runs };
}
