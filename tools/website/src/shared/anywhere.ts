// A shared team that is for any map: where somebody can play it.

import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import type { Place } from "../leaderboard/leaderboard";
import { mostOn } from "../measured/known";
import type { MapOf } from "../site/data";
import type { Now } from "../site/now";

/** All maps and missions for so many people that can be simulated, by their names. The one that is chosen on the other pages is first. */
export function placesFor(game: Game, maps: readonly MapOf[], people: number, now: Now): Place[] {
  const last = maps.find((it) => it.slug === now.map)?.id;
  return game.facts.maps
    .filter((it) => !it.farm && mostOn(it) >= people && (it.modes.normal || it.modes.hard))
    .sort((a, b) => Number(b.id === last) - Number(a.id === last) || a.name.localeCompare(b.name))
    .map((it) => ({ map: it.id, farm: null, mode: it.modes[now.mode] ? now.mode : it.modes.hard ? "hard" : "normal" }));
}

/** The team on the map that is chosen on the other pages, if it can play there. */
export function takenTo(game: Game, maps: readonly MapOf[], team: Team, now: Now): Team {
  const last = maps.find((it) => it.slug === now.map)?.id;
  const place = placesFor(game, maps, team.members.length, now).find((it) => it.map === last);
  return place ? { ...team, ...place } : team;
}
