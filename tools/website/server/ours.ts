// The routes of our bots, each map with its way on foot.

import bots from "../src/community/bots.json";
import ways from "../src/community/ways.json";
import type { BotRoutes, Walk } from "../src/community/routes.ts";
import type { Point } from "../src/route-planner/way.ts";

// Both files are written by programs that know nothing about types: scripts/bot-routes/trace.py
const read = bots as unknown as BotRoutes;
/** One for each map of a route. */
const walks = ways as unknown as Record<string, (Walk | null)[]>;

export const OURS: BotRoutes = {
  maps: read.maps,
  routes: read.routes.map((route) => ({
    ...route,
    legs: route.legs.map((leg, at) => {
      const walk = walks[route.id]?.[at];
      return walk ? { ...leg, walk } : leg;
    }),
  })),
};

/** Where our bots walk on the ground of a map, by its number. */
export const WALKED: ReadonlyMap<number, Point[][]> = OURS.routes
  .flatMap((it) => it.legs)
  .reduce((all, { map, walk }) => {
    const on = walk?.on ?? map;
    return walk && on > 0 ? all.set(on, [...(all.get(on) ?? []), ...walk.lines]) : all;
  }, new Map<number, Point[][]>());
