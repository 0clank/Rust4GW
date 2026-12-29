// What the pages of the routes ask the server.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { listRoutes, listTrips, ourRoute } from "../../server/routes";
import { oneShared } from "../../server/shared";
import type { SharedOne } from "../shared/shared";
import type { OneOfOurs } from "./routes";

const asking = createServerFn({ method: "GET" }).middleware([withStore]);

export const askRoutes = asking.handler(async ({ context: { store } }) => listRoutes(store, (await whoIs(theAuth, getRequest().headers))?.id ?? null));

export const askTrips = asking.handler(async ({ context: { store } }) => listTrips(store));

/** One of ours, or one that somebody shares. */
export type AnyRoute = { ours: OneOfOurs } | { shared: SharedOne };

/** As text, because the server does not say what the content is. `null` if there is none with this address. */
export const askRoute = asking.validator(z.object({ id: z.string().max(80) })).handler(async ({ data: { id }, context: { store } }): Promise<string> => {
  const ours = ourRoute(id);
  if (ours) return JSON.stringify({ ours } satisfies AnyRoute);
  const shared = await oneShared(store, id, await whoIs(theAuth, getRequest().headers));
  return JSON.stringify(shared?.kind === "way" ? ({ shared } satisfies AnyRoute) : null);
});
