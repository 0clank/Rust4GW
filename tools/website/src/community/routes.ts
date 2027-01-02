// Routes: those of bots, which scripts/bot-routes/trace.py reads out of ours, and those that people share from the route planner.

import type { FarmMember } from "../build-editor/facts";
import type { Mode } from "../build-editor/team";
import { reachOf, type Part, type Point } from "../route-planner/way";
import type { MapOf } from "../site/data";

/** What our bots do with their routes. All that people share are farms. Those of the campaign are not in the list: src/campaign */
export const ROUTE_KINDS = {
  farm: { one: "Farm", many: "Farms" },
  vanquish: { one: "Vanquish", many: "Vanquishes" },
  campaign: { one: "Part of the campaign", many: "Campaign" },
} as const;
export type RouteKind = keyof typeof ROUTE_KINDS;
export type ListedKind = Exclude<RouteKind, "campaign">;

/** `use` is anything that is clicked on, `exit` leads to the next map, and at `stay` the heroes wait. */
export type RouteDoing = "walk" | "fight" | "pull" | "among" | "talk" | "use" | "exit" | "stay";

export interface RoutePart {
  do: RouteDoing;
  points: Point[];
  /** How far around the points it is about foes, if somebody has said so. */
  reach?: number;
}

export interface RouteStep {
  /** Empty if nobody has given it a name. */
  name: string;
  parts: RoutePart[];
}

/** The way on foot over a map, around its walls. For our bots, `mcp ways` finds it as the bot does in the game. */
export interface Walk {
  /** Whether it is only in the outpost of a mission that has another ground. Both have the same number, and the ground of the map is that of the mission. */
  outpost?: boolean;
  /** Whether it begins where the player comes in. If nobody knows where that is, it begins at the first place. */
  in?: boolean;
  /** From corner to corner. Nobody can walk from the end of one line to the next one: the game takes the player there, or a door opens. */
  lines: Point[][];
}

/** All that happens on one map before the next one. */
export interface RouteLeg {
  map: number;
  /** Whether it is an outpost. */
  town: boolean;
  steps: RouteStep[];
  /** Nothing if nobody has to go anywhere. */
  walk?: Walk;
}

export interface BotRoute {
  /** Its part of the address: `/routes/mantids` */
  id: string;
  /** In the folder `bots`. */
  file: string;
  /** Changes with that file and its script. */
  of: string;
  kind: RouteKind;
  name: string;
  about: string;
  /** The quests and missions that a step of the campaign plays, by the names in their addresses. */
  quests?: string[];
  /** The quest or mission that it comes before, if it plays none of the story: a side quest, or the way to an outpost. */
  before?: string;
  /** Only for this class. */
  profession?: string;
  /** Of one run, as its author says. */
  minutes: number | null;
  /** `null`: the one that is set in the game. */
  mode: Mode | null;
  /** The outpost that it begins in. `null`: wherever the player is. */
  start: number | null;
  /** Each is another build that can play it. */
  players: FarmMember[];
  heroes: FarmMember[];
  /** With the player. `null`: any. */
  size: number | null;
  /** In through the exit and straight back out, once before the first run. */
  first: { map: number; points: Point[] } | null;
  /** The leg that each later run begins with, if it is not the first one. */
  again: number | null;
  legs: RouteLeg[];
}

/** What is known of maps that nobody has recorded, by their numbers. The file of the maps does not have them. */
export type Unseen = Record<string, Pick<MapOf, "name" | "region" | "campaign">>;

export interface BotRoutes {
  maps: Unseen;
  routes: BotRoute[];
}

/** A row of the list. */
export interface RouteRow {
  id: string;
  name: string;
  kind: ListedKind;
  by: string;
  /** Nobody has drawn it: a bot goes there. */
  isOurs: boolean;
  isMine: boolean;
  /** Without outposts, each once. */
  maps: number[];
  mode: Mode | null;
  classes: string[];
  seconds: number | null;
  stars: number | null;
  ratings: number;
  copies: number;
}

export interface RouteList {
  unseen: Unseen;
  rows: RouteRow[];
}

/** A route that kills something or opens chests, as the farm finder wants it. */
export interface Trip extends Pick<RouteRow, "id" | "name" | "by" | "isOurs" | "maps" | "mode" | "seconds"> {
  about: string;
  /** With the player. `null`: any. */
  party: number | null;
  /** The outpost before the first map of a way that somebody shares. */
  from?: number;
  /** Without outposts. */
  legs: { map: number; parts: RoutePart[]; walk?: Walk }[];
}

export interface Trips {
  unseen: Unseen;
  trips: Trip[];
}

/** That of a bot with those of its maps that nobody has recorded. */
export interface OneOfOurs {
  unseen: Unseen;
  route: BotRoute;
}

/** The maps that are no outposts, each once. If there are only outposts, those. */
export function mapsOf(legs: readonly Pick<RouteLeg, "map" | "town">[]): number[] {
  const outside = legs.filter((it) => !it.town);
  return [...new Set((outside.length > 0 ? outside : legs).map((it) => it.map))];
}

/** Where the player goes on a map, one after the other. */
export const lineOf = (steps: readonly Pick<RouteStep, "parts">[]): Point[] => steps.flatMap((it) => it.parts.filter((part) => part.do !== "stay").flatMap((part) => part.points));

/** What tells where the player goes on a map. */
export interface OnFoot {
  steps: readonly Pick<RouteStep, "parts">[];
  walk?: Walk | undefined;
}

/** The same as lines on the ground. Without the way on foot it goes straight from place to place. */
export const linesOf = ({ walk, steps }: OnFoot): Point[][] => walk?.lines ?? [lineOf(steps)];

/** Of what somebody has drawn: its points go around the walls already, but where one comes in is not one of them. */
export const walkFrom = (start: Point | null, steps: readonly Pick<RouteStep, "parts">[]): Walk => (start ? { in: true, lines: [[start, ...lineOf(steps)]] } : { lines: [lineOf(steps)] });

/** What happens on the ground when somebody has drawn this. What happens wherever the player is has no place of its own. */
export function placed(part: Part): RoutePart[] {
  switch (part.do) {
    case "walk":
      return [{ do: "walk", points: part.points }];
    case "pull":
    case "among":
    case "fight":
      return [{ do: part.do, points: [part.at], ...(part.range === undefined ? {} : { reach: reachOf(part.range) }) }];
    case "stay":
    case "exit":
      return [{ do: part.do, points: [part.at] }];
    default:
      return [];
  }
}

/** Of one run, as the author of the bot says. */
export const secondsIn = ({ minutes }: Pick<BotRoute, "minutes">) => (minutes === null ? null : minutes * 60);

/** The farm of a bot, as the farm finder wants it. */
export const tripOf = (route: BotRoute): Omit<Trip, "by"> => ({
  id: route.id,
  name: route.name,
  isOurs: true,
  about: route.about,
  maps: mapsOf(route.legs),
  mode: route.mode,
  seconds: secondsIn(route),
  party: route.size,
  legs: route.legs.filter((it) => !it.town).map(({ map, steps, walk }) => ({ map, parts: steps.flatMap((it) => it.parts), ...(walk ? { walk } : {}) })),
});
