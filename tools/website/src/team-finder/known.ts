// What the team finder and the vanquish guide know before anybody plays.

import { useEffect, useState } from "react";
import { loadExperiments, type Experiments } from "../build-editor/experiments";
import { Game } from "../build-editor/numbers";
import { loadPresets, type Presets } from "../build-editor/presets";
import { loadOverview, loadPlayers, type Overview, type Players } from "../measured/measured";
import { follow, loadFacts } from "../site/load";
import { whyOf } from "../site/words";

export interface Known {
  game: Game;
  presets: Presets;
  experiments: Experiments;
  overview: Overview | null;
  players: Players | null;
}

async function readKnown(): Promise<Known> {
  const [facts, [presets, experiments, overview, players]] = await Promise.all([
    loadFacts(),
    follow("teams", () => Promise.all([loadPresets(), loadExperiments(), loadOverview(), loadPlayers()])),
  ]);
  return { game: new Game(facts), presets, experiments, overview, players };
}

export function useKnown(): { known: Known | null; wrong: string } {
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(whyOf(error))), []);
  return { known, wrong };
}
