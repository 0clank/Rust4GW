// The teams that the build editor keeps in this browser.

import { useEffect, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { lastTeam, SAVED, savedTeams } from "../build-editor/store";
import type { Candidate } from "../measured/known";
import { hearArrived } from "../site/kept";
import { yourTeams, type YourTeam } from "./teams";

/** Somebody may go to the build editor and come back, so it looks again. Not while something plays: then `running` has a value. */
export function useYours(game: Game, known: readonly Candidate[], running: { current: unknown }): YourTeam[] {
  const read = () => yourTeams(savedTeams(game.basics), lastTeam(game.basics), known);
  const [yours, setYours] = useState(read);
  useEffect(() => {
    const look = () => void (running.current || setYours(read()));
    addEventListener("focus", look);
    addEventListener("pageshow", look);
    const end = hearArrived((key) => void (key === SAVED && look()));
    return () => {
      end();
      removeEventListener("focus", look);
      removeEventListener("pageshow", look);
    };
  }, []);
  return yours;
}
