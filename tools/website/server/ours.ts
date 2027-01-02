// The routes of our bots, each map with its way on foot.

import bots from "../src/community/bots.json";
import ways from "../src/community/ways.json";
import { tripOf, type BotRoutes, type Trip, type Walk } from "../src/community/routes.ts";
import type { Point } from "../src/route-planner/way.ts";
import { noteOf } from "./route-notes.ts";

// Both files are written by programs that know nothing about types: scripts/bot-routes/trace.py
const read = bots as unknown as BotRoutes;
/** One for each map of a route. */
const walks = ways as unknown as Record<string, (Walk | null)[]>;

export const OURS: BotRoutes = {
  maps: read.maps,
  routes: read.routes.map((route) => ({
    ...route,
    about: noteOf(route.file, route.about),
    legs: route.legs.map((leg, at) => {
      const walk = walks[route.id]?.[at];
      return walk ? { ...leg, walk } : leg;
    }),
  })),
};

/** The farms of our bots, for the weeks of Nicholas. */
export const OUR_TRIPS: Omit<Trip, "by">[] = OURS.routes.filter((it) => it.kind === "farm").map(tripOf);

/** Where our bots walk on the ground of a map, by its number. */
export const WALKED: ReadonlyMap<number, Point[][]> = OURS.routes
  .flatMap((it) => it.legs)
  .reduce((all, { map, walk }) => (walk && !walk.outpost ? all.set(map, [...(all.get(map) ?? []), ...walk.lines]) : all), new Map<number, Point[][]>());
