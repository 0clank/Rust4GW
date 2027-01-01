// What the pages ask the server about contests: to enter one, and to play what was played in it.

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { onlyAdmins, signedIn, withStore } from "../../server/asked";
import { enter, entering, forgetName, withdraw } from "../../server/contests";
import { theGame } from "../../server/game";
import { contestWith } from "../../server/kinds";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { idOnly } from "../../server/shared";
import type { Entered, Setting } from "./contest";

const which = z.object({ contest: z.string().max(60) });
const GONE = "This contest is not there any more.";

const entries = new Limit(30, 60);
export const enterContest = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .validator(entering)
  .handler(async ({ data, context: { store, me } }): Promise<Entered> => {
    if (!entries.allows(me.id)) refuse(429, "That was too often. Wait an hour.");
    return enter(store, await theGame(), (await contestWith(store, data.contest)) ?? refuse(404, GONE), me, data);
  });

export const withdrawFrom = createServerFn({ method: "POST" })
  .middleware([signedIn])
  .validator(which)
  .handler(async ({ data, context: { store, me } }) => withdraw(store, (await contestWith(store, data.contest)) ?? refuse(404, GONE), me.id));

/** For whoever gets a link to a film of it. As text, because the server does not say what a bot is. */
export const askSetting = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(which)
  .handler(async ({ data, context: { store } }): Promise<string> => {
    const contest = await contestWith(store, data.contest);
    if (!contest) return "null";
    const { id, map, farm, mode, seeds, bot, options, frozen } = contest;
    return JSON.stringify({ id, map, farm, mode, seeds, bot, options, frozen } satisfies Setting);
  });

/** An admin does not like how somebody has called their team. */
export const forgetThisName = createServerFn({ method: "POST" })
  .middleware([onlyAdmins])
  .validator(idOnly)
  .handler(({ data: { id }, context: { store } }) => forgetName(store, id));
