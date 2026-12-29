// The routes of the tab Community: those of our bots, and those that people share.

import bots from "../src/community/bots.json";
import { mapsOf, placed, ROUTE_KINDS, type BotRoutes, type OneOfOurs, type RouteList, type RouteRow, type Trip, type Trips } from "../src/community/routes.ts";
import { secondsOfAll } from "../src/route-planner/way.ts";
import { listShared, stepsOfShared } from "./shared.ts";
import type { Store } from "./store/open.ts";

// The file is written by a program that knows nothing about types
export const OURS = bots as unknown as BotRoutes;

const kinds = Object.keys(ROUTE_KINDS);
const inOrder = (a: RouteRow, b: RouteRow) => kinds.indexOf(a.kind) - kinds.indexOf(b.kind) || a.name.localeCompare(b.name);
const ours: RouteRow[] = OURS.routes.map(({ id, name, kind, legs, mode, minutes, players }) => ({
  id,
  name,
  kind,
  by: null,
  isMine: false,
  maps: mapsOf(legs),
  mode,
  classes: [...new Set(players.map((it) => it.profession).filter((it) => it !== "" && it !== "any"))],
  seconds: minutes === null ? null : minutes * 60,
  stars: null,
  ratings: 0,
  copies: 0,
})).toSorted(inOrder);

/** Those that people share first, the best ones at the top, and then ours by what they are for and by their names. */
export async function listRoutes(store: Store, me: string | null): Promise<RouteList> {
  const [shared, steps] = await Promise.all([listShared(store, me, "way"), stepsOfShared(store)]);
  const theirs = shared.map(({ id, name, by, isMine, map, mode, classes, stars, ratings, copies }): RouteRow => {
    const own = steps.get(id) ?? [];
    return { id, name, kind: "farm", by, isMine, maps: [map], mode, classes: classes.slice(0, 1), seconds: own.length > 0 ? secondsOfAll(own) : null, stars, ratings, copies };
  });
  return { unseen: OURS.maps, rows: [...theirs, ...ours] };
}

const ourTrips: Trip[] = OURS.routes
  .filter((it) => it.kind === "farm" || it.kind === "run")
  .map(({ id, name, about, legs, mode, minutes, size }) => ({
    id,
    name,
    by: null,
    about,
    maps: mapsOf(legs),
    mode,
    seconds: minutes === null ? null : minutes * 60,
    party: size,
    legs: legs.filter((it) => !it.town).map(({ map, steps }) => ({ map, parts: steps.flatMap((it) => it.parts) })),
  }));

/** The farms and runs of our bots, and what people share, with their places. */
export async function listTrips(store: Store): Promise<Trips> {
  const [shared, steps] = await Promise.all([listShared(store, null, "way"), stepsOfShared(store)]);
  const theirs = shared.map(({ id, name, by, map, mode, classes }): Trip => {
    const own = steps.get(id) ?? [];
    return { id, name, by, about: "", maps: [map], mode, seconds: own.length > 0 ? secondsOfAll(own) : null, party: classes.length, legs: [{ map, parts: own.flatMap((it) => it.parts.flatMap(placed)) }] };
  });
  return { unseen: OURS.maps, trips: [...theirs, ...ourTrips] };
}

export function ourRoute(id: string): OneOfOurs | null {
  const route = OURS.routes.find((it) => it.id === id);
  if (!route) return null;
  const used = new Set([...route.legs.map((it) => it.map), ...(route.first ? [route.first.map] : [])].map(String));
  return { unseen: Object.fromEntries(Object.entries(OURS.maps).filter(([map]) => used.has(map))), route };
}
