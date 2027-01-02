// What all server functions need: who asks, and whether they may.

import { createMiddleware } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { theAuth, whoIs, type Auth, type Who } from "./auth.ts";
import { giveOurs } from "./given.ts";
import { firstCollections } from "./our-collections.ts";
import { refuse } from "./refuse.ts";
import { theStore, type Store } from "./store/open.ts";

export const withStore = createMiddleware({ type: "function" }).server(async ({ next }) => {
  const store = await theStore();
  if (!store) refuse(503, "The database does not answer. Try again in a minute.");
  return next({ context: { store: store satisfies Store } });
});

/** The same, with everything in it that comes with the website. */
export const withOurs = createMiddleware({ type: "function" })
  .middleware([withStore])
  .server(async ({ next, context }) => {
    await giveOurs(context.store);
    return next();
  });

/** The same, with the collections that come with it. */
export const withCollections = createMiddleware({ type: "function" })
  .middleware([withOurs])
  .server(async ({ next, context }) => {
    await firstCollections(context.store);
    return next();
  });

export const signedIn = createMiddleware({ type: "function" })
  .middleware([withStore])
  .server(async ({ next }) => {
    const me: Who | null = await whoIs(theAuth, getRequest().headers);
    if (!me) refuse(401, "You are not signed in any more.");
    const auth: Auth | null = await theAuth();
    return next({ context: { me, auth: auth! } });
  });

export const onlyAdmins = createMiddleware({ type: "function" })
  .middleware([signedIn])
  .server(async ({ next, context }) => {
    if (!context.me.isAdmin) refuse(403, "Only admins can do this.");
    return next();
  });
