import "@fontsource/zen-antique/latin-400.css";
import "@fontsource/zen-kaku-gothic-new/latin-400.css";
import "@fontsource/zen-kaku-gothic-new/latin-500.css";
import "@fontsource/zen-kaku-gothic-new/latin-700.css";
import "./style.css";
import { render } from "preact";
import { App } from "./app";
import type { Facts } from "./facts";
import { Game } from "./numbers";
import { lastTeam, unpacked } from "./store";

const page = document.getElementById("page")!;

async function begin() {
  render(<p class="starting">Reading skills, armor and maps</p>, page);
  const answer = await fetch("/facts.json");
  if (!answer.ok) throw new Error("The facts about the game could not be read from world/world.db.");
  const game = new Game((await answer.json()) as Facts);
  const code = /^#team=(.+)$/.exec(location.hash)?.[1];
  const shared = code ? await unpacked(game.basics, code) : null;
  // Otherwise it would come back with every reload, instead of what was changed
  if (code) history.replaceState(null, "", location.pathname);
  render(<App game={game} first={shared ?? lastTeam(game.basics)} isBroken={code !== undefined && !shared} />, page);
}

begin().catch((error: unknown) => {
  const why = error instanceof Error ? error.message : String(error);
  render(<p class="starting wrong">The build editor cannot start. {why}</p>, page);
});
