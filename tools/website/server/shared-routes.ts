// The farms and vanquishes of our bots, as the account of ours shares them: given.ts. Those of the campaign have pages of their own.

import { mapsOf } from "../src/community/routes.ts";
import type { Gift } from "./given.ts";
import { OURS } from "./ours.ts";
import { withoutNull } from "./shared.ts";

/** Classes that say nothing: the bot takes whatever the player has. */
const ANY = ["", "any"];

export const sharedRoutes = (): Gift[] =>
  OURS.routes
    .filter((it) => it.kind !== "campaign")
    .map((route) => ({
      id: route.id,
      kind: "route",
      name: route.name,
      note: route.about,
      content: withoutNull(route),
      map: mapsOf(route.legs)[0]!,
      // In the route itself it can be the one that is set in the game
      mode: route.mode ?? "normal",
      classes: [...new Set(route.players.map((it) => it.profession).filter((it) => !ANY.includes(it)))],
      teamId: null,
    }));
