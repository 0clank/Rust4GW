// The routes of the tab Community: those of our bots, and those that people share.

import { mapsOf, placed, walkFrom, type BotRoute, type ListedKind, type OneOfOurs, type RouteList, type RouteRow, type Trip, type Trips } from "../src/community/routes.ts";
import { legsOf, secondsOf } from "../src/route-planner/way.ts";
import { OURS } from "./ours.ts";
import { listShared, waysOfShared } from "./shared.ts";
import type { Store } from "./store/open.ts";

type Listed = BotRoute & { kind: ListedKind };
/** The campaign has a page of its own. */
const listed = OURS.routes.filter((it): it is Listed => it.kind !== "campaign");
/** Farms, and then vanquishes. */
const inOrder = (a: RouteRow, b: RouteRow) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name);
const ours: RouteRow[] = listed.map(({ id, name, kind, legs, mode, minutes, players }) => ({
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
  const [shared, drawn] = await Promise.all([listShared(store, me, "way"), waysOfShared(store)]);
  const theirs = shared.map(({ id, name, by, isMine, map, mode, classes, stars, ratings, copies }): RouteRow => {
    const own = drawn.get(id)?.steps ?? [];
    return { id, name, kind: "farm", by, isMine, maps: [...new Set(legsOf({ map, steps: own }).map((it) => it.map))], mode, classes: classes.slice(0, 1), seconds: own.length > 0 ? secondsOf({ map, steps: own }) : null, stars, ratings, copies };
  });
  return { unseen: OURS.maps, rows: [...theirs, ...ours] };
}

const ourTrips: Trip[] = OURS.routes
  .filter((it) => it.kind === "farm")
  .map(({ id, name, about, legs, mode, minutes, size }) => ({
    id,
    name,
    by: null,
    about,
    maps: mapsOf(legs),
    mode,
    seconds: minutes === null ? null : minutes * 60,
    party: size,
    legs: legs.filter((it) => !it.town).map(({ map, steps, walk }) => ({ map, parts: steps.flatMap((it) => it.parts), ...(walk ? { walk } : {}) })),
  }));

/** The farms of our bots, and what people share, with their places. */
export async function listTrips(store: Store): Promise<Trips> {
  const [shared, drawn] = await Promise.all([listShared(store, null, "way"), waysOfShared(store)]);
  const theirs = shared.map(({ id, name, by, map, mode, classes }): Trip => {
    const { from, steps: own = [] } = drawn.get(id) ?? {};
    const legs = legsOf({ map, steps: own }).map(({ map, steps, start }) => {
      const parts = steps.flatMap((it) => it.parts.flatMap(placed));
      return { map, parts, walk: walkFrom(start, [{ parts }]) };
    });
    return { id, name, by, about: "", maps: [...new Set(legs.map((it) => it.map))], mode, seconds: own.length > 0 ? secondsOf({ map, steps: own }) : null, party: classes.length, ...(from === undefined ? {} : { from }), legs };
  });
  return { unseen: OURS.maps, trips: [...theirs, ...ourTrips] };
}

export function ourRoute(id: string): OneOfOurs | null {
  const route = OURS.routes.find((it) => it.id === id);
  if (!route) return null;
  const used = new Set([...route.legs.map((it) => it.map), ...(route.first ? [route.first.map] : [])].map(String));
  return { unseen: Object.fromEntries(Object.entries(OURS.maps).filter(([map]) => used.has(map))), route };
}

/** Those of our routes that are a part of the campaign, in its order. */
const played = OURS.routes.filter((it) => it.kind === "campaign");

/** All quests and missions that our bots play, by the names in their addresses. */
export const playedQuests = (): string[] => [...new Set(played.flatMap((it) => it.quests ?? []))];

/** How our bots play a quest or a mission, and what they do right before it. Nothing if none of them does. */
export const playedBy = (slug: string): OneOfOurs[] => played.filter((it) => it.quests?.includes(slug) || it.before === slug).flatMap((it) => ourRoute(it.id) ?? []);
