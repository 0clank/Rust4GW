// Plays a run with a word about everybody in it, which makes a film of it. All of it is on the device of the viewer.

import { simulateHere } from "../build-editor/browser";
import type { Game } from "../build-editor/numbers";
import { nameOfPlace } from "../build-editor/places";
import { simulate, type Line, type Run } from "../build-editor/runs";
import type { Team } from "../build-editor/team";
import { askSetting } from "../contest/calls";
import type { Setting } from "../contest/contest";
import { playSeeds } from "../contest/play";
import { Shelf } from "../site/kept";
import { FORMAT, type Film, type Filmed } from "./film";

/** The last films, by their links: as many as one press of the button can play. A long run has about 2 MB. */
const FILMS = new Shelf<Film>("cinema.films", { most: 20, version: FORMAT });
export const keptFilm = (link: string) => FILMS.read(link);
export const keepFilm = (link: string, film: Film) => FILMS.keep(link, film);

export const filmOf = (game: Game, team: Team, run: Run, film: Filmed): Film => ({ format: FORMAT, name: nameOfPlace(game, team), team, run, film });

/** The film of a run of a contest, which has a simulation of its own. `party` is what the simulation is told about the team. */
export async function playFilmIn(game: Game, setting: Setting, team: Team, party: object, seed: number, hear: (line: Line) => void, signal: AbortSignal): Promise<Film> {
  let run: Run | null = null;
  let film: Filmed | null = null;
  await playSeeds(setting, party, [seed], { run: (it) => void (run = it), film: (it) => void (film = it), line: hear }, signal);
  if (!run || !film) throw new Error("The simulation did not tell enough for a film.");
  return filmOf(game, team, run, film);
}

/** The same for a link, which only has the team. */
export async function playFilmOf(game: Game, contest: string, team: Team, seed: number, hear: (line: Line) => void, signal: AbortSignal): Promise<Film> {
  const setting = JSON.parse(await askSetting({ data: { contest } })) as Setting | null;
  if (!setting) throw new Error("The contest of this run is not there any more.");
  const { map, farm, mode } = setting;
  const own: Team = { ...team, map, farm, mode };
  return playFilmIn(game, setting, own, game.partyFile(own), seed, hear, signal);
}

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
