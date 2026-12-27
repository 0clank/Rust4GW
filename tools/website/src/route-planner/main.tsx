import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import type { Facts } from "../build-editor/facts";
import { Game } from "../build-editor/numbers";
import { useFiles, Waiting } from "../database/frame";
import { RoutePlanner } from "./planner";
import { readLink } from "./store";
import type { Way } from "./way";

interface Known {
  game: Game;
  link: Way | "broken" | null;
}

async function readKnown(): Promise<Known> {
  const facts = await fetch("/facts.json");
  if (!facts.ok) throw new Error("The facts about the game could not be read from world/world.db.");
  const game = new Game((await facts.json()) as Facts);
  const link = await readLink(game, location.hash);
  // What is changed from now on is not in the link any more
  if (link !== null) history.replaceState(null, "", location.pathname + location.search);
  return { game, link };
}

function Page() {
  const { files, failed } = useFiles("maps", "foes");
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(String(error))), []);
  return files && known ? <RoutePlanner maps={files.maps.maps} foes={files.foes.foes} {...known} /> : <Waiting failed={failed || wrong} what="map" />;
}
render(<Page />, document.getElementById("page")!);
