// What the page of the weekly tournament and the cinema ask the server.

import { createServerFn } from "@tanstack/react-start";
import { getRequest } from "@tanstack/react-start/server";
import { z } from "zod";
import { withStore } from "../../server/asked";
import { theAuth, whoIs } from "../../server/auth";
import { idOnly } from "../../server/shared";
import { lastFinals, pageOf, raceOf, teamOfFinalist } from "../../server/tournament";
import type { Finals, TournamentPage } from "./tournament";
import { isRound, isWeek } from "./week";

const week = z.string().refine(isWeek);

export const askTournament = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(z.object({ week }))
  .handler(async ({ data, context: { store } }): Promise<string> => {
    const page: TournamentPage = await pageOf(store, data.week, await whoIs(theAuth, getRequest().headers));
    return JSON.stringify(page);
  });

export const askLastFinals = createServerFn({ method: "GET" })
  .middleware([withStore])
  .handler(({ context: { store } }): Promise<Finals | null> => lastFinals(store));

/** As text, because the server does not say what is in a team. */
export const askRace = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(z.object({ week, round: z.number().refine(isRound), duel: z.number().int().min(0).max(7), game: z.number().int().min(0).max(9) }))
  .handler(async ({ data, context: { store } }): Promise<string> => JSON.stringify(await raceOf(store, data)));

/** As text as well. */
export const askFinalist = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(idOnly.extend({ week }))
  .handler(async ({ data, context: { store } }): Promise<string> => JSON.stringify(await teamOfFinalist(store, data.week, data.id)));
