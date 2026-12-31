import "../site/look.css";
import "../site/board.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { whyOf } from "../site/words";
import { App } from "./app";
import { Game } from "./numbers";
import { lastTeam } from "./store";
import type { Team } from "./team";

interface Known {
  game: Game;
  first: Team | null;
}

async function readKnown(): Promise<Known> {
  const game = new Game(await loadFacts());
  return { game, first: lastTeam(game.basics) };
}

export function BuildEditor() {
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(whyOf(error))), []);
  if (known) return <App {...known} />;
  return (
    <>
      <Bar at="build-editor" />
      <LoadingScreen of={openedTool("build-editor")} failed={wrong} />
    </>
  );
}
