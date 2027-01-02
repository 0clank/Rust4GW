// The routes of the tab Community: those of bots, and those that people draw and share. The campaign has those of its quests and missions.

import { mapsOf, placed, secondsIn, tripOf, walkFrom, type BotRoute, type OneOfOurs, type RouteList, type RouteRow, type Trip, type Trips } from "../src/community/routes.ts";
import { farmedBy } from "../src/community/farmed.ts";
import { legsOf, secondsOf } from "../src/route-planner/way.ts";
import { OURS } from "./ours.ts";
import { aboutBotRoutes, botFarms, listShared, waysOfShared } from "./shared.ts";
import type { Store } from "./store/open.ts";

/** All that everybody may see, the best ones first. */
export async function listRoutes(store: Store, me: string | null): Promise<RouteList> {
  const [shared, drawn, bots] = await Promise.all([listShared(store, me, "way", "route"), waysOfShared(store), aboutBotRoutes(store)]);
  const rows = shared.flatMap(({ id, kind, name, by, isMine, map, mode, classes, stars, ratings, copies }): RouteRow[] => {
    const row = { id, name, by, isMine, stars, ratings, copies };
    if (kind === "route") {
      const about = bots.get(id);
      return about ? [{ ...row, isOurs: true, gives: farmedBy(id), maps: mapsOf(about.legs), mode: about.mode, classes, seconds: secondsIn(about) }] : [];
    }
    const { steps = [], gives } = drawn.get(id) ?? {};
    return [{ ...row, isOurs: false, gives: gives ? [gives] : [], maps: [...new Set(legsOf({ map, steps }).map((it) => it.map))], mode, classes: classes.slice(0, 1), seconds: steps.length > 0 ? secondsOf({ map, steps }) : null }];
  });
  return { unseen: OURS.maps, rows };
}

/** The same farms with their places. Vanquishes are in the recorded runs of whole maps. */
export async function listTrips(store: Store): Promise<Trips> {
  const [shared, drawn, farms] = await Promise.all([listShared(store, null, "way", "route"), waysOfShared(store), botFarms(store)]);
  const trips = shared.flatMap(({ id, kind, name, by, map, mode, classes }): Trip[] => {
    if (kind === "route") {
      const route = farms.get(id);
      return route ? [{ ...tripOf(route), by }] : [];
    }
    const { from, steps: own = [] } = drawn.get(id) ?? {};
    const legs = legsOf({ map, steps: own }).map(({ map, steps, start }) => {
      const parts = steps.flatMap((it) => it.parts.flatMap(placed));
      return { map, parts, walk: walkFrom(start, [{ parts }]) };
    });
    return [{ id, name, by, isOurs: false, about: "", maps: [...new Set(legs.map((it) => it.map))], mode, seconds: own.length > 0 ? secondsOf({ map, steps: own }) : null, party: classes.length, ...(from === undefined ? {} : { from }), legs }];
  });
  return { unseen: OURS.maps, trips };
}

/** The route with those of its maps that nobody has recorded. */
export function withUnseen(route: BotRoute): OneOfOurs {
  const used = new Set([...route.legs.map((it) => it.map), ...(route.first ? [route.first.map] : [])].map(String));
  return { unseen: Object.fromEntries(Object.entries(OURS.maps).filter(([map]) => used.has(map))), route };
}

/** Those of our routes that are a part of the campaign, in its order. */
const played = OURS.routes.filter((it) => it.kind === "campaign");

export function campaignRoute(id: string): OneOfOurs | null {
  const route = played.find((it) => it.id === id);
  return route ? withUnseen(route) : null;
}

/** All quests and missions that our bots play, by the names in their addresses. */
export const playedQuests = (): string[] => [...new Set(played.flatMap((it) => it.quests ?? []))];

/** How our bots play a quest or a mission, and what they do right before it. Nothing if none of them does. */
export const playedBy = (slug: string): OneOfOurs[] => played.filter((it) => it.quests?.includes(slug) || it.before === slug).map(withUnseen);
