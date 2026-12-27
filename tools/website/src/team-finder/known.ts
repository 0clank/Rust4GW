// What the team finder and the vanquish guide know before anybody plays.

import { useEffect, useState } from "preact/hooks";
import { loadExperiments, type Experiments } from "../build-editor/experiments";
import type { Facts } from "../build-editor/facts";
import { Game } from "../build-editor/numbers";
import { loadPresets, type Presets } from "../build-editor/presets";
import { loadOverview, loadPlayers, type Overview, type Players } from "../measured/measured";

export interface Known {
  game: Game;
  presets: Presets;
  experiments: Experiments;
  overview: Overview | null;
  players: Players | null;
}

async function readKnown(): Promise<Known> {
  const [facts, presets, experiments, overview, players] = await Promise.all([fetch("/facts.json"), loadPresets(), loadExperiments(), loadOverview(), loadPlayers()]);
  if (!facts.ok) throw new Error("The facts about the game could not be read from world/world.db.");
  return { game: new Game((await facts.json()) as Facts), presets, experiments, overview, players };
}

export function useKnown(): { known: Known | null; wrong: string } {
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(String(error))), []);
  return { known, wrong };
}
