// The leaderboards of this server, for its pages, for the public API and for the bot of Discord.

import type { Found, Board, Place, PlaceRow } from "../src/leaderboard/leaderboard.ts";
import { answers } from "./answers.ts";
import { theGame } from "./game.ts";
import { knownFor, namesOfKnown } from "./known.ts";
import { boardOf, foundIn, placesOf } from "./leaderboard.ts";
import type { Store } from "./store/open.ts";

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

export async function aboutNow() {
  const game = await theGame();
  return { game, version: await answers().version(), names: namesOfKnown(await knownFor(game)) };
}

export const allPlaces = (store: Store): Promise<PlaceRow[]> =>
  remembered("places", async () => {
    const { game, version, names } = await aboutNow();
    return placesOf(store, game, version, names);
  });

const keyOf = ({ map, farm, mode }: Place) => JSON.stringify([map, farm, mode]);

export const oneBoard = (store: Store, place: Place): Promise<Board> =>
  remembered(`board ${keyOf(place)}`, async () => {
    const { version, names } = await aboutNow();
    return boardOf(store, version, place, names);
  });

/** For the team finder. */
export const foundAt = (store: Store, place: Place): Promise<Found> =>
  remembered(`found ${keyOf(place)}`, async () => {
    const { version, names } = await aboutNow();
    return foundIn(store, version, place, names);
  });
