// What the pages ask the server about teams, ways and builds that people share.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { signedIn, withOurs, withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { talliesOfShared } from "../../server/comments";
import { theGame } from "../../server/game";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { copied, idOnly, listShared, oneShared, rate, rated, reported, reportShared, share, sharing, takeBack } from "../../server/shared";
import { visitor } from "../../server/visitor";
import type { SharedOne, SharedRow } from "./shared";

const asking = createServerFn({ method: "GET" }).middleware([withOurs]);
const doing = createServerFn({ method: "POST" }).middleware([signedIn]);

/** Ways are among the routes: community/calls.ts */
export const askShared = asking.handler(async ({ context: { store } }): Promise<SharedRow[]> => {
  const me = await whoIs(theAuth, getRequest().headers);
  const [rows, said] = await Promise.all([listShared(store, me?.id ?? null, "team"), talliesOfShared(store)]);
  return rows.map((it) => ({ ...it, said: said[it.id] }));
});

/** Builds and hero teams, which are for any map. */
export const askListed = asking
  .validator(z.object({ kind: z.enum(["build", "hero", "heroes"]) }))
  .handler(async ({ data: { kind }, context: { store } }): Promise<SharedRow[]> => listShared(store, (await whoIs(theAuth, getRequest().headers))?.id ?? null, kind));

/** As text, because the server does not say what the content is. */
export const askOne = asking.validator(idOnly).handler(async ({ data: { id }, context: { store } }): Promise<string> => {
  const one: SharedOne | null = await oneShared(store, id, await whoIs(theAuth, getRequest().headers));
  return JSON.stringify(one);
});

const sharings = new Limit(20, 10);
export const shareThis = doing.validator(sharing).handler(async ({ data, context: { store, me } }) => {
  if (!sharings.allows(me.id)) refuse(429, "That was too often. Wait a few minutes.");
  return share(store, await theGame(), me.id, data);
});

const ratings = new Limit(60, 10);
export const rateThis = doing.validator(rated).handler(async ({ data, context: { store, me } }) => {
  if (!ratings.allows(me.id)) refuse(429, "That was too often. Wait a few minutes.");
  await rate(store, me, data);
});

const reports = new Limit(10, 60);
export const reportThis = doing.validator(reported).handler(async ({ data, context: { store, me } }) => {
  if (!reports.allows(me.id)) refuse(429, "That was too often. Wait an hour.");
  await reportShared(store, me, data);
});

export const takeThisBack = doing.validator(idOnly).handler(async ({ data: { id }, context: { store, me } }) => takeBack(store, me.id, id));

/** Each address counts once an hour for one of them. */
const copies = new Limit(1, 60);
export const countCopy = createServerFn({ method: "POST" })
  .middleware([withStore])
  .validator(idOnly)
  .handler(async ({ data: { id }, context: { store } }) => {
    if (copies.allows(`${visitor()} ${id}`)) await copied(store, id);
  });
