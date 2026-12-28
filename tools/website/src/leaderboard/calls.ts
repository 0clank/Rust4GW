// What the pages ask the server about simulated runs.

import { createServerFn } from "@tanstack/react-start";
import { z } from "zod";
import { answers } from "../../server/answers";
import { withStore } from "../../server/asked";
import { tally } from "../../server/counting";
import { theGame } from "../../server/game";
import { knownFor, namesOfKnown } from "../../server/known";
import { boardOf, collect, foundIn, MOST_SENT, placesOf, senderOf, sent, testedTeam } from "../../server/leaderboard";
import { Limit } from "../../server/limits";
import { refuse } from "../../server/refuse";
import { visitor } from "../../server/visitor";
import { HandedOut, workFor } from "../../server/work";
import { MODES } from "../build-editor/team";
import type { Board, PlaceRow } from "./leaderboard";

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

/** What many ask for is only read once in so many milliseconds. */
const FRESH = 10_000;
const read = new Map<string, { until: number; made: Promise<unknown> }>();
function remembered<T>(key: string, make: () => Promise<T>): Promise<T> {
  const now = Date.now();
  const known = read.get(key);
  if (known && known.until > now) return known.made as Promise<T>;
  for (const [other, { until }] of read) if (until <= now) read.delete(other);
  const made = make();
  read.set(key, { until: now + FRESH, made });
  made.catch(() => read.delete(key));
  return made;
}
const about = async () => {
  const game = await theGame();
  return { game, version: await answers().version(), names: namesOfKnown(await knownFor(game)) };
};

export const askPlaces = createServerFn({ method: "GET" })
  .middleware([withStore])
  .handler(({ context: { store } }): Promise<PlaceRow[]> =>
    remembered("places", async () => {
      const { game, version, names } = await about();
      return placesOf(store, game, version, names);
    }),
  );

export const askBoard = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(place)
  .handler(({ data, context: { store } }): Promise<Board> =>
    remembered(JSON.stringify([data.map, data.farm, data.mode]), async () => {
      const { version, names } = await about();
      return boardOf(store, version, data, names);
    }),
  );

/** For the team finder. As text, because the server does not say what a team is. */
export const askFound = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(place)
  .handler(({ data, context: { store } }): Promise<string> =>
    remembered(`found ${JSON.stringify([data.map, data.farm, data.mode])}`, async () => {
      const { version, names } = await about();
      return JSON.stringify(await foundIn(store, version, data, names));
    }),
  );

/** One team, as text as well. */
export const askTested = createServerFn({ method: "GET" })
  .middleware([withStore])
  .validator(z.object({ id: z.string().max(40) }))
  .handler(async ({ data: { id }, context: { store } }): Promise<string> => JSON.stringify(await testedTeam(store, id)));

const out = new HandedOut();
const asking = new Limit(120, 10);
/** What to play for others, as text. */
export const askWork = createServerFn({ method: "POST" })
  .middleware([withStore])
  .validator(z.object({ runs: z.number().int().min(1).max(40), at: place.pick({ map: true, mode: true }).nullable() }))
  .handler(async ({ data, context: { store } }): Promise<string> => {
    if (!asking.allows(visitor())) refuse(429, "That was too often. Wait a few minutes.");
    const { game, version } = await about();
    return JSON.stringify(await workFor({ store, known: await knownFor(game), version, out, ...data }));
  });
