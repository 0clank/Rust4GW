import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Game } from "../build-editor/numbers";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { loadFacts } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { whyOf } from "../site/words";
import { RoutePlanner } from "./planner";
import { readLink } from "./store";
import type { Way } from "./way";

interface Known {
  game: Game;
  link: Way | "broken" | null;
}

async function readKnown(): Promise<Known> {
  const game = new Game(await loadFacts());
  const link = await readLink(game, location.hash);
  // What is changed from now on is not in the link any more
  if (link !== null) history.replaceState(null, "", location.pathname + location.search);
  return { game, link };
}

export function RoutePlannerPage() {
  const { files, failed } = useFiles("maps", "foes");
  const [known, setKnown] = useState<Known | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => void readKnown().then(setKnown, (error: unknown) => setWrong(whyOf(error))), []);
  if (files && known) return <RoutePlanner maps={files.maps.maps} foes={files.foes.foes} {...known} />;
  return (
    <>
      <Bar at="route-planner" />
      <LoadingScreen of={openedTool("route-planner")} failed={failed || wrong} />
    </>
  );
}
