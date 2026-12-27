// What a team plays: a map, a mission or a farm.

import type { GameMap } from "./facts";
import type { Game } from "./numbers";
import type { Team } from "./team";

/** Nothing if the simulation does not know it. */
export const placeOf = (game: Game, { map, farm }: Pick<Team, "map" | "farm">): GameMap | undefined =>
  game.facts.maps.find((it) => it.id === map && (it.farm ? it.name : null) === farm);

/** "Wajjun Bazaar", also for what the simulation does not know. */
export const nameOfPlace = (game: Game, team: Pick<Team, "map" | "farm">) => placeOf(game, team)?.name ?? team.farm ?? `Map ${team.map}`;
