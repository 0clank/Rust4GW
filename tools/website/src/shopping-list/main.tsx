import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useState } from "react";
import { loadExperiments } from "../build-editor/experiments";
import { readLink } from "../build-editor/link";
import { Game } from "../build-editor/numbers";
import { loadPresets } from "../build-editor/presets";
import type { Team } from "../build-editor/team";
import { useFiles } from "../database/frame";
import { candidates } from "../measured/known";
import { Bar } from "../site/bar";
import { follow, loadFacts } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { whyOf } from "../site/words";
import { ShoppingList } from "./page";
import { choicesOf, type Choice } from "./teams";

interface Read {
  game: Game;
  choices: Choice[];
}

async function readTeams(): Promise<Read> {
  const [facts, [presets, experiments]] = await Promise.all([loadFacts(), follow("teams", () => Promise.all([loadPresets(), loadExperiments()]))]);
  const game = new Game(facts);
  const link = await readLink(game, location.hash);
  const linked: Team | null = link === null || link === "broken" ? null : link.team;
  return { game, choices: choicesOf(game, linked, candidates(game, presets, experiments, game.facts.maps[0]!.id)) };
}

export function ShoppingListPage() {
  const { files, failed } = useFiles("sources");
  const [read, setRead] = useState<Read | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readTeams().then(setRead, (error: unknown) => setWrong(whyOf(error))), []);
  return (
    <>
      <Bar at="shopping-list" />
      {files && read ? <ShoppingList sources={files.sources} {...read} /> : <LoadingScreen of={openedTool("shopping-list")} failed={failed || wrong} />}
    </>
  );
}
