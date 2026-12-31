// Plays a run with a word about everybody in it, which makes a film of it. All of it is on the device of the viewer.

import { simulateHere } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { nameOfPlace } from "../build-editor/places";
import { simulate, type Line, type Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { Shelf } from "../site/kept";
import { FORMAT, type Film, type Filmed } from "./film";

/** The last films, by their links: as many as one press of the button can play. A long run has about 2 MB. */
const FILMS = new Shelf<Film>("cinema.films", { most: 20, version: FORMAT });
export const keptFilm = (link: string) => FILMS.read(link);
export const keepFilm = (link: string, film: Film) => FILMS.keep(link, film);

export const filmOf = (game: Game, team: Team, run: Run, film: Filmed): Film => ({ format: FORMAT, name: nameOfPlace(game, team), team, run, film });

export async function playFilm(game: Game, team: Team, seed: number, hear: (line: Line) => void, signal: AbortSignal): Promise<Film> {
  let run: Run | null = null;
  let film: Filmed | null = null;
  let failed: string | null = null;
  const play = game.facts.plays === "browser" ? simulateHere : simulate;
  const listen = (line: Line) => {
    if (line.is === "run") run = line;
    else if (line.is === "film") film = line;
    else if (line.is === "failed") failed = line.error;
    else hear(line);
  };
  await play(game, team, { runs: 1, seed, film: true }, listen, signal);
  if (failed !== null) throw new Error(failed);
  if (!run || !film) throw new Error("The simulation did not tell enough for a film.");
  return filmOf(game, team, run, film);
}
