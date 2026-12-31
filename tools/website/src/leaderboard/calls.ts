// What the pages ask the server about simulated runs.

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { answers } from "../../server/answers";
import { withStore } from "../../server/asked";
import { aboutNow, allPlaces, anyTeam, foundAt, oneBoard, overallNow } from "../../server/boards";
import { tally } from "../../server/counting";
import { theGame } from "../../server/game";
import { knownFor } from "../../server/known";
import { collect, MOST_SENT, senderOf, sent } from "../../server/leaderboard";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { theStore } from "../../server/store/open";
import { visitor } from "../../server/visitor";
import { HandedOut, workFor } from "../../server/work";
import { MODES } from "../build-editor/team";
import type { Board, PlaceRow } from "./leaderboard";
import { FIELDS, SIZES, type OverallBoard } from "./overall";

/** A fast computer plays a few in a second. */
const sending = new Limit(6_000, 10);

export const sendRuns = createServerFn({ method: "POST" })
  .middleware([withStore])
  .validator(sent)
  .handler(async ({ data, context: { store } }) => {
    const who = visitor();
    const runs = data.teams.reduce((sum, it) => sum + it.runs.length, 0);
    if (runs > MOST_SENT) refuse(400, "These are too many runs at once.");
    if (!sending.allows(who, Math.max(1, runs))) refuse(429, "That was too often. Wait a few minutes.");
    const [game, version] = await Promise.all([theGame(), answers().version()]);
    const kept = await collect(store, game, version, senderOf(who), data);
    tally("run", kept);
    return kept;
  });

const place = z.object({ map: z.number().int(), farm: z.string().max(60).nullable(), mode: z.enum(MODES) });

export const askPlaces = createServerFn({ method: "GET" })
  .middleware([withStore])
  .handler(({ context: { store } }): Promise<PlaceRow[]> => allPlaces(store));

export const askBoard = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(place)
  .handler(({ data, context: { store } }): Promise<Board> => oneBoard(store, data));

/** For the team finder. As text, because the server does not say what a team is. */
export const askFound = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(place)
  .handler(async ({ data, context: { store } }): Promise<string> => JSON.stringify(await foundAt(store, data)));

/** One team, as text as well. */
export const askTested = createServerFn({ method: "GET" })
  .validator(z.object({ id: z.string().max(40) }))
  .handler(async ({ data: { id } }): Promise<string> => JSON.stringify(await anyTeam(await theStore(), id)));

/** The best teams overall. They are there without a database too. */
export const askOverall = createServerFn({ method: "GET" })
  .validator(z.object({ on: z.enum(FIELDS).default("maps"), size: z.literal(SIZES), mode: z.enum(MODES) }))
  .handler(async ({ data }): Promise<OverallBoard> => overallNow(await theStore(), data));

const out = new HandedOut();
const asking = new Limit(120, 10);
/** What to play for others, as text. */
export const askWork = createServerFn({ method: "POST" })
  .middleware([withStore])
  .validator(z.object({ runs: z.number().int().min(1).max(40), at: z.union([place.pick({ map: true, mode: true }), z.literal("missions")]).nullable() }))
  .handler(async ({ data, context: { store } }): Promise<string> => {
    if (!asking.allows(visitor())) refuse(429, "That was too often. Wait a few minutes.");
    const { game, version } = await aboutNow();
    return JSON.stringify(await workFor({ store, known: await knownFor(game), version, out, ...data }));
  });
