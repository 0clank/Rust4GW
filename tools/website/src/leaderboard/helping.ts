// Lets this browser play teams for the leaderboards, for as long as somebody lets it.

import { useEffect, useRef, useState } from "react";
import { playersHere, playJobs } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { keep, readKept } from "../site/kept";
import { askWork } from "./calls";
import type { Place, Work } from "./leaderboard";
import { isSending, setSending } from "./send";

const HELPED = "leaderboard.helped";
/** More than any device plays at once. */
const MOST_PLAYERS = 99;
/** For each player, before it asks for the next work. */
const ROUNDS = 2;
/** The server takes no more: calls.ts */
const MOST_ASKED = 40;
/** After something went wrong, or when there is nothing to play, in milliseconds. */
const PAUSE = 30_000;

export interface Helping {
  /** Runs that this browser has played for others, also before. */
  total: number;
  now: { place: Pick<Place, "map" | "mode"> | null; done: number; of: number } | null;
  failed: string;
  start: () => void;
  stop: () => void;
}

const readTotal = () => {
  const kept = readKept(HELPED);
  return typeof kept === "number" && kept > 0 ? kept : 0;
};

/** `at` is where to help, and `null` is where it is needed most. */
export function useHelping(game: Game | null, at: Pick<Place, "map" | "mode"> | null): Helping {
  const [total, setTotal] = useState(readTotal);
  const [now, setNow] = useState<Helping["now"]>(null);
  const [failed, setFailed] = useState("");
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), [at?.map, at?.mode]);

  const helpOnce = async (game: Game, signal: AbortSignal) => {
    const runs = Math.min(MOST_ASKED, playersHere(MOST_PLAYERS) * ROUNDS);
    const work = JSON.parse(await askWork({ data: { runs, at } })) as Work | null;
    signal.throwIfAborted();
    if (!work) throw new Error("Everything has been played often enough. Thank you!");
    const place = { map: work.map, mode: work.mode };
    setNow({ place, done: 0, of: work.jobs.length });
    // The same team is one object for the simulation, so that it is only prepared once
    const teams = new Map<string, Work["jobs"][number]["team"]>();
    const jobs = work.jobs.map(({ team, seed }) => {
      const key = JSON.stringify(team);
      if (!teams.has(key)) teams.set(key, team);
      return { team: teams.get(key)!, seed };
    });
    await playJobs(
      game,
      jobs,
      () => {
        const next = readTotal() + 1;
        keep(HELPED, next);
        setTotal(next);
        setNow((it) => it && { ...it, done: it.done + 1 });
      },
      signal,
    );
  };

  const start = async () => {
    if (!game || running.current) return;
    const stop = new AbortController();
    running.current = stop;
    // Whoever helps wants the results to arrive
    if (!isSending()) setSending(true);
    setFailed("");
    setNow({ place: null, done: 0, of: 0 });
    // So that a device that is left alone does not go to sleep
    const awake = await navigator.wakeLock?.request("screen").catch(() => null);
    while (!stop.signal.aborted) {
      try {
        await helpOnce(game, stop.signal);
        setFailed("");
      } catch (error) {
        if (stop.signal.aborted) break;
        setFailed(error instanceof Error ? error.message : String(error));
        await new Promise<void>((done) => {
          const timer = setTimeout(done, PAUSE);
          stop.signal.addEventListener("abort", () => (clearTimeout(timer), done()), { once: true });
        });
      }
    }
    awake?.release().catch(() => null);
    if (running.current === stop) {
      running.current = null;
      setNow(null);
    }
  };
  return { total, now, failed, start: () => void start(), stop: () => running.current?.abort() };
}
