// What the pages of the routes ask the server.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { withOurs } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { campaignRoute, listRoutes, listTrips, playedBy, playedQuests, withUnseen } from "../../server/routes";
import { oneShared } from "../../server/shared";
import type { SharedOne } from "../shared/shared";
import type { BotRoute, OneOfOurs } from "./routes";

const asking = createServerFn({ method: "GET" }).middleware([withOurs]);

export const askRoutes = asking.handler(async ({ context: { store } }) => listRoutes(store, (await whoIs(theAuth, getRequest().headers))?.id ?? null));

export const askTrips = asking.handler(async ({ context: { store } }) => listTrips(store));

/** The quests and missions that our bots play, by the names in their addresses. */
export const askPlayedQuests = createServerFn({ method: "GET" }).handler(async () => playedQuests());

/** How our bots play a quest or a mission, as the text of `OneOfOurs[]`. */
export const askPlayed = createServerFn({ method: "GET" })
  .validator(z.object({ slug: z.string().max(80) }))
  .handler(async ({ data: { slug } }) => JSON.stringify(playedBy(slug)));

export interface AnyRoute {
  /** Nothing for a way that somebody has drawn. */
  ours: OneOfOurs | null;
  /** Nothing for a part of the campaign, which nobody shares. Without its content if that is in `ours`. */
  shared: SharedOne | null;
}

/** As text, because the server does not say what the content is. `null` if there is none with this address. */
export const askRoute = asking.validator(z.object({ id: z.string().max(80) })).handler(async ({ data: { id }, context: { store } }): Promise<string> => {
  const ofCampaign = campaignRoute(id);
  if (ofCampaign) return JSON.stringify({ ours: ofCampaign, shared: null } satisfies AnyRoute);
  const shared = await oneShared(store, id, await whoIs(theAuth, getRequest().headers));
  if (shared?.kind === "route") return JSON.stringify({ ours: withUnseen(shared.content as BotRoute), shared: { ...shared, content: null } } satisfies AnyRoute);
  return JSON.stringify(shared?.kind === "way" ? ({ ours: null, shared } satisfies AnyRoute) : null);
});
