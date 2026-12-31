// Lets a team play on a map in this browser, and makes the guide of what happens to it.

import { useEffect, useRef, useState } from "react";
import { playersHere, playJobs } from "../build-editor/browser";
import type { GameMap } from "../build-editor/facts";
import { mostOn, type Candidate } from "../measured/known";
import { shortOf } from "../measured/links";
import type { MeasuredMap } from "../measured/measured";
import { NOTHING } from "../measured/results";
import { keptOf, sumOfMap, type Kept } from "../measured/sums";
import { slugOf, type Group, type MapOf } from "../site/data";
import { loadGroups } from "../site/load";
import { changed, randomFrom, type Pool } from "../team-finder/change";
import type { Have } from "../team-finder/have";
import type { Known } from "../team-finder/known";
import { jobsFor, tryChanges, withRun, type Entry, type Trying } from "../team-finder/search";
import { guideFor, keepBetter, keepGuide, runsOf } from "./store";

/** A run differs from the next one, and after so many the dangers stay the same. */
export const RUNS = 10;
/** More than any device plays at once. */
const MOST_PLAYERS = 99;

export interface Doing {
  done: number;
  /** Nothing while it tries changes, which has no end. */
  of: number | null;
  trying: Trying | null;
}

export interface Guide {
  sum: MeasuredMap | null;
  /** What it is made of, once somebody asked for it or it has played. */
  runs: readonly Kept[] | null;
  /** With its own runs. */
  entry: Entry;
  /** The best change so far. */
  better: Entry | null;
  /** In so many runs the player was dead and nobody could help. */
  stranded: number;
  doing: Doing | null;
  failed: string;
}

export function useGuide(known: Known, map: MapOf, place: GameMap, chosen: Entry, teams: readonly Candidate[], { have, mine }: { have: Have; mine: ReadonlySet<string> }) {
  const { game } = known;
  const start = (): Guide => {
    const kept = guideFor(game.basics, map.slug, chosen.key);
    const entry = { ...chosen, known: NOTHING, hint: NOTHING, own: kept?.own ?? NOTHING, costs: kept?.costs ?? [] };
    return { sum: kept?.sum ?? null, runs: null, entry, better: kept?.better ?? null, stranded: kept?.stranded ?? 0, doing: null, failed: "" };
  };
  const [guide, setGuide] = useState(start);
  const runs = useRef<Kept[]>([]);
  const running = useRef<AbortController | null>(null);
  const change = (next: (guide: Guide) => Partial<Guide>) => setGuide((it) => ({ ...it, ...next(it) }));
  // Another team
  const at = useRef(chosen.key);
  useEffect(() => {
    if (at.current === chosen.key) return;
    at.current = chosen.key;
    running.current?.abort();
    runs.current = [];
    setGuide(start());
  }, [chosen.key]);
  useEffect(() => () => running.current?.abort(), []);

  const work = async (doing: Doing, what: (signal: AbortSignal) => Promise<void>) => {
    const stop = new AbortController();
    running.current?.abort();
    running.current = stop;
    change(() => ({ doing, failed: "" }));
    // So that a device that is left alone does not go to sleep
    const awake = await navigator.wakeLock?.request("screen").catch(() => null);
    let failed = "";
    try {
      await what(stop.signal);
    } catch (error) {
      if (!stop.signal.aborted) failed = error instanceof Error ? error.message : String(error);
    } finally {
      awake?.release().catch(() => null);
      if (running.current === stop) {
        running.current = null;
        change(() => ({ doing: null, failed }));
      }
    }
  };

  const play = () =>
    work({ done: 0, of: RUNS, trying: null }, async (signal) => {
      if (runs.current.length === 0) runs.current = await runsOf(map.slug, chosen.key);
      signal.throwIfAborted();
      const isWhole = runs.current.length === guide.entry.own.runs;
      if (!isWhole) runs.current = [];
      let entry: Entry = isWhole ? guide.entry : { ...guide.entry, own: NOTHING, costs: [] };
      const groups: Group[] = await loadGroups(map.id);
      signal.throwIfAborted();
      const jobs = jobsFor([entry], () => RUNS);
      await playJobs(
        game,
        jobs,
        (_, run) => {
          runs.current = [...runs.current, keptOf(run)];
          entry = withRun(entry, run);
          const { key, name, team } = entry;
          const played = { key, name: shortOf(name), classes: team.members.map((it) => it.profession), runs: runs.current };
          const sum = sumOfMap(map.id, mostOn(place), [played], groups, (skill) => game.skillName(skill));
          const stranded = runs.current.filter((it) => it.isStranded).length;
          keepGuide({ map: map.slug, team: key, sum, own: entry.own, costs: entry.costs, stranded, better: null }, runs.current);
          change(({ doing }) => ({ sum, runs: runs.current, entry, stranded, better: null, doing: doing && { ...doing, done: doing.done + 1 } }));
        },
        signal,
      );
    });

  /** For the heatmap. */
  const readRuns = async () => {
    const all = await runsOf(map.slug, chosen.key);
    // Another team was chosen in the meantime, or it plays already
    if (at.current === chosen.key) change(({ runs }) => ({ runs: runs ?? all }));
  };

  const tryBetter = () =>
    work({ done: 0, of: null, trying: null }, (signal) => {
      const pool: Pool = {
        // What somebody plays themselves stays
        players: [],
        heroes: teams.flatMap(({ team }) => team.members.slice(1).map((member) => ({ name: `the ${member.profession} of ${shortOf(team.name)}`, member }))),
      };
      const random = randomFrom(Date.now());
      const canHave = (skill: string) => !have.onlyMine || mine.has(slugOf(skill));
      return tryChanges(
        guide.better ?? guide.entry,
        {
          change: (team) => changed(game, team, pool, { have, mine, canHave }, random),
          play: (jobs, hear, signal) => playJobs(game, jobs, hear, signal),
          hear: () => change(({ doing }) => ({ doing: doing && { ...doing, done: doing.done + 1 } })),
          tell: (trying) => change(({ doing }) => ({ doing: doing && { ...doing, trying } })),
          found: (better) => {
            keepBetter(map.slug, chosen.key, better);
            change(() => ({ better }));
          },
          atOnce: playersHere(MOST_PLAYERS),
        },
        signal,
      );
    });

  return { guide, play, readRuns, tryBetter, stop: () => running.current?.abort() };
}
