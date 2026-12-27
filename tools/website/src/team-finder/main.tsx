import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import { loadExperiments, type Experiments } from "../build-editor/experiments";
import type { Facts } from "../build-editor/facts";
import { Game } from "../build-editor/numbers";
import { loadPresets, type Presets } from "../build-editor/presets";
import { useFiles, Waiting } from "../database/frame";
import { loadOverview, loadPlayers, type Overview, type Players } from "../measured/measured";
import { TeamFinder } from "./finder";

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

function Page() {
  const { files, failed } = useFiles("maps");
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(String(error))), []);
  return files && known ? <TeamFinder maps={files.maps.maps} known={known} /> : <Waiting failed={failed || wrong} what="teams" />;
}
render(<Page />, document.getElementById("page")!);
