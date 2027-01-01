// Plays a puzzle fight with one's own team: always the same five runs, straight to the boss, in the simulation of this month.

import { useEffect, useRef, useState } from "react";
import type { Game } from "../build-editor/numbers";
import type { Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import type { Contest, Entering } from "../contest/contest";
import { playContest } from "../contest/play";
import type { Played } from "../leaderboard/leaderboard";
import { whyOf } from "../site/words";

export interface Fought {
  team: Team;
  /** Those that still play are missing. */
  runs: { played: Played; whole: Run }[];
  /** What the server wants to know of it, once all are over. */
  entering: Entering | null;
}

export interface Fight {
  fought: Fought | null;
  isBusy: boolean;
  failed: string;
  start: (team: Team) => void;
  stop: () => void;
}

export function useFight(game: Game, contest: Contest, ended: (team: Team, runs: Played[]) => void): Fight {
  const [fought, setFought] = useState<Fought | null>(null);
  const [failed, setFailed] = useState("");
  const [isBusy, setBusy] = useState(false);
  const running = useRef<AbortController | null>(null);
  const stop = () => running.current?.abort();
  useEffect(() => stop, []);
  const start = (team: Team) => {
    stop();
    const now = new AbortController();
    running.current = now;
    const runs: Fought["runs"] = [];
    const played = (played: Played, whole: Run) => {
      if (running.current !== now) return;
      runs.push({ played, whole });
      setFought({ team, runs: [...runs], entering: null });
    };
    setFought({ team, runs: [], entering: null });
    setFailed("");
    setBusy(true);
    playContest(game, contest, team, { played }, now.signal)
      .then((entering) => {
        if (running.current !== now) return;
        setFought({ team, runs: [...runs], entering });
        ended(team, entering.runs);
      })
      .catch((error: unknown) => void (now.signal.aborted || setFailed(whyOf(error))))
      .finally(() => void (running.current === now && setBusy(false)));
  };
  return { fought, isBusy, failed, start, stop };
}
