// The leaderboards of this server, for its pages, for the public API and for the bot of Discord.

import type { Found, Board, Place, PlaceRow } from "../src/leaderboard/leaderboard.ts";
import type { Overall, OverallBoard } from "../src/leaderboard/overall.ts";
import { answers } from "./answers.ts";
import { theGame } from "./game.ts";
import { knownFor, namesOfKnown } from "./known.ts";
import { aboutTeams, boardOf, foundIn, placesOf, sums, testedTeam } from "./leaderboard.ts";
import { measuredFor, oursIn, overallOf, standings, wantedIn, type Standing } from "./overall.ts";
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
  const known = await knownFor(game);
  return { game, version: await answers().version(), names: namesOfKnown(known), oursAt: await oursIn(known) };
}

export const allPlaces = (store: Store): Promise<PlaceRow[]> =>
  remembered("places", async () => {
    const { game, version, names, oursAt } = await aboutNow();
    return placesOf(store, game, version, names, oursAt);
  });

const keyOf = ({ map, farm, mode }: Place) => JSON.stringify([map, farm, mode]);

export const oneBoard = (store: Store, place: Place): Promise<Board> =>
  remembered(`board ${keyOf(place)}`, async () => {
    const { version, names, oursAt } = await aboutNow();
    return boardOf(store, version, place, names, oursAt(place));
  });

/** For the team finder. */
export const foundAt = (store: Store, place: Place): Promise<Found> =>
  remembered(`found ${keyOf(place)}`, async () => {
    const { version, names } = await aboutNow();
    return foundIn(store, version, place, names);
  });

/** All lists of the best teams overall. Without a database, they have what we have measured. */
const standingsNow = (store: Store | null): Promise<Standing[]> =>
  remembered(`standings ${store !== null}`, async () => {
    const { game, version } = await aboutNow();
    return standings(store ? await sums(store) : [], await knownFor(game), version);
  });

export const overallNow = (store: Store | null, which: Overall): Promise<OverallBoard> =>
  remembered(`overall ${JSON.stringify([which.on, which.size, which.mode, store !== null])}`, async () => overallOf(store, await knownFor(await theGame()), await standingsNow(store), which));

/** The teams that the server plays again wherever somebody has played them, because all of it counts for them. */
export const wantedNow = async (store: Store): Promise<Set<string>> => wantedIn(await standingsNow(store));

/** A team of any leaderboard, as the build editor reads it. */
export async function anyTeam(store: Store | null, id: string): Promise<unknown> {
  const { teams } = await measuredFor(await knownFor(await theGame()));
  return teams.get(id)?.team ?? (store && (await testedTeam(store, id)));
}

/** The same with its name, if it is a known one or somebody shares it. */
export async function testedWithName(store: Store, id: string): Promise<{ team: unknown; name: string | null } | null> {
  const own = (await measuredFor(await knownFor(await theGame()))).teams.get(id);
  if (own) return own;
  const team = await testedTeam(store, id);
  return team ? { team, name: (await aboutTeams(store, [id])).get(id)?.shared?.name ?? null } : null;
}
