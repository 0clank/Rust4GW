import "../site/look.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Bar } from "../site/bar";
import { App } from "./app";
import type { Facts } from "./facts";
import { Game } from "./numbers";
import { lastTeam } from "./store";
import type { Team } from "./team";

interface Known {
  game: Game;
  first: Team | null;
}

async function readKnown(): Promise<Known> {
  const answer = await fetch("/facts.json");
  if (!answer.ok) throw new Error("The facts about the game could not be read from world/world.db.");
  const game = new Game((await answer.json()) as Facts);
  return { game, first: lastTeam(game.basics) };
}

export function BuildEditor() {
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(error instanceof Error ? error.message : String(error))), []);
  if (known) return <App {...known} />;
  return (
    <>
      <Bar at="build-editor" />
      {wrong ? <p className="starting wrong">The build editor cannot start. {wrong}</p> : <p className="starting">Reading skills, armor and maps</p>}
    </>
  );
}
