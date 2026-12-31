// What the page asks the server about films. The films themselves go through server/films-here.ts

import { createMiddleware, createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { signedIn } from "../../server/asked";
import { allFilms, dropFilm } from "../../server/films";
import { refuse } from "../../server/refuse";
import { mayMake, mayWatch } from "./film";

const watchers = createMiddleware({ type: "function" })
  .middleware([signedIn])
  .server(async ({ next, context }) => {
    if (!mayWatch(context.me)) refuse(403, "Only admins can do this.");
    return next();
  });

const makers = createMiddleware({ type: "function" })
  .middleware([signedIn])
  .server(async ({ next, context }) => {
    if (!mayMake(context.me)) refuse(403, "Only admins can do this.");
    return next();
  });

export const askFilms = createServerFn({ method: "GET" })
  .middleware([watchers])
  .handler(({ context: { store } }) => allFilms(store));

export const dropThisFilm = createServerFn({ method: "POST" })
  .middleware([makers])
  .validator(z.object({ id: z.string().max(40) }))
  .handler(({ data: { id }, context: { store } }) => dropFilm(store, id));
