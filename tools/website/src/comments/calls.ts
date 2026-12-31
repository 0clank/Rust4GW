// What the pages ask the server about what players say of teams.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { signedIn, withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { about, commentsOn, reportComment, said, say, talliesOf, unsay } from "../../server/comments";
import { theGame } from "../../server/game";
import { knownFor, namesOfKnown } from "../../server/known";
import { onePlace } from "../../server/leaderboard";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { idOnly } from "../../server/shared";
import type { Comments, Tally } from "./comments";

const names = async () => namesOfKnown(await knownFor(await theGame()));

const asking = createServerFn({ method: "GET" }).middleware([withStore]);
const doing = createServerFn({ method: "POST" }).middleware([signedIn]);

export const askComments = asking.validator(about).handler(async ({ data, context: { store } }): Promise<Comments> => commentsOn(store, await names(), data, await whoIs(theAuth, getRequest().headers)));

/** For the lines of a leaderboard: of one place, or of all of them. */
export const askTallies = asking.validator(z.object({ at: onePlace.nullable() })).handler(({ data: { at }, context: { store } }): Promise<Record<string, Tally>> => talliesOf(store, at));

const sayings = new Limit(20, 60);
export const sayThis = doing.validator(said).handler(async ({ data, context: { store, me } }) => {
  if (!sayings.allows(me.id)) refuse(429, "That was too often. Wait an hour.");
  await say(store, await theGame(), await names(), me, data);
});

export const unsayThis = doing.validator(idOnly).handler(({ data: { id }, context: { store, me } }) => unsay(store, me, id));

const reports = new Limit(20, 60);
export const reportThisComment = doing.validator(idOnly).handler(async ({ data: { id }, context: { store, me } }) => {
  if (!reports.allows(me.id)) refuse(429, "That was too often. Wait an hour.");
  await reportComment(store, me, id);
});
