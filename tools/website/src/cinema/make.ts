// Makes a film of a run: plays it once more, now with a word about everybody, and gives it to the server.

import { simulateHere } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { nameOfPlace } from "../build-editor/places";
import { simulate, type Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { FILMS, FORMAT, pageOf, type Film, type Filmed } from "./film";

/** The same seed plays the same run, unless something in the simulation has changed. Then the film shows the new one. Gives back the address. */
export async function makeFilm(game: Game, team: Team, seed: number, signal: AbortSignal): Promise<string> {
  let run: Run | null = null;
  let film: Filmed | null = null;
  let failed: string | null = null;
  const play = game.facts.plays === "browser" ? simulateHere : simulate;
  await play(
    game,
    team,
    { runs: 1, seed, film: true },
    (line) => {
      if (line.is === "run") run = line;
      else if (line.is === "film") film = line;
      else if (line.is === "failed") failed = line.error;
    },
    signal,
  );
  if (failed !== null) throw new Error(failed);
  if (!run || !film) throw new Error("The simulation did not tell enough for a film.");
  const made: Film = { format: FORMAT, name: nameOfPlace(game, team), team, run, film };
  const packed = new Blob([JSON.stringify(made)]).stream().pipeThrough(new CompressionStream("gzip"));
  const answer = await fetch(FILMS, { method: "POST", headers: { "content-type": "application/gzip" }, body: await new Response(packed).blob(), signal });
  const said = (await answer.json()) as { id?: string; error?: string };
  if (!answer.ok || !said.id) throw new Error(said.error ?? `The server did not take the film (${answer.status}).`);
  return pageOf(said.id);
}
