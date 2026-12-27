// Ways that come with the program: the bots of farms that do nothing but what can be drawn.

import type { Game } from "../build-editor/numbers";
import { teamOfFarm } from "../build-editor/farms";
import type { MapOf } from "../site/data";
import { fromBot, type FromBot, type Way } from "./way";

const FILES = import.meta.glob<unknown>("../../../../bots/farms/*.json", { eager: true, import: "default" });

/** Throws if the file of a bot is no way, or says something about its party that is not in the game. */
export function wayFrom(game: Game, maps: readonly MapOf[], value: unknown): Way {
  const { way, party }: FromBot = fromBot(value, maps);
  const team = teamOfFarm(game, { id: way.map, name: way.name }, { about: null, mode: way.mode, party });
  return { ...way, team: { ...team, farm: null } };
}

export function examples(game: Game, maps: readonly MapOf[]): Way[] {
  return Object.values(FILES).flatMap((file) => {
    try {
      return [wayFrom(game, maps, file)];
    } catch {
      // Most farms fight their way or talk to somebody
      return [];
    }
  });
}
