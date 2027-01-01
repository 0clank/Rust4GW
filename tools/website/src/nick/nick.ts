// What the page shows of what Nicholas wants in a week. The server puts it together before anybody asks: server/nick.ts

import type { Mode } from "../build-editor/team";
import type { PlaceOfRoute } from "../community/places";
import type { BotRoute } from "../community/routes";
import type { Point } from "../route-planner/way";
import type { Solo } from "./solo";

/** A map on the way, and the line over it from corner to corner. */
export interface LegThere {
  map: number;
  /** In the map viewer, if it is there. */
  slug: string | null;
  name: string;
  hasGround: boolean;
  /** Where one comes in, and then the way to the next map. Of the last one, and where nobody knows a way, only the first point or nothing. */
  line: Point[];
}

/** From an outpost to a map. */
export interface WayThere {
  /** `null`: it can only be reached in another way, such as with a scroll. */
  from: string | null;
  /** It is a mission, and begins in its outpost. */
  isMission: boolean;
  legs: LegThere[];
}

interface Farm {
  /** With the player. `null`: nobody says so. */
  party: number | null;
  /** Of one run. */
  seconds: number | null;
  /** The maps of it, as they are called. */
  where: string;
}

/** One of our bots plays it. */
export interface OurFarm extends Farm, Pick<BotRoute, "legs" | "first" | "again"> {
  kind: "ours";
  id: string;
  name: string;
  about: string;
  mode: Mode | null;
  /** The maps on the way by their numbers, and with "town" behind it the outpost with this number. */
  places: Record<string, PlaceOfRoute>;
}

/** It worked in the simulation: scripts/nick/play.ts */
export interface SimulatedFarm extends Farm {
  kind: "simulated";
  solo: Solo;
  slug: string;
  way: WayThere;
  spots: Point[];
}

/** From a wiki, or only where those are who drop it. */
export interface KnownFarm extends Farm {
  kind: "known" | "area";
  what: string;
  /** The page that says so. */
  source: string;
  way: WayThere;
  /** Where those who drop it stand on the last map. */
  spots: Point[];
  /** They are from a list, and nobody has recorded them. */
  isAboutRight: boolean;
}

export type FarmOfNick = OurFarm | SimulatedFarm | KnownFarm;

/** Somebody who gives the wanted thing for something else. */
export interface Trader {
  slug: string;
  name: string;
  where: string;
}

export interface Dropper {
  slug: string;
  name: string;
  profession: string | null;
  picture: string | null;
}

/** A line of the list with all weeks. */
export interface NickRow {
  at: number;
  /** For one gift. */
  amount: number;
  item: string;
  /** In our list of items. Nothing if it is not in there. */
  slug: string | null;
  map: string;
  region: string | null;
  campaign: string | null;
  /** The best farm that we know, and whether one can do it alone. */
  farm: string | null;
  isSolo: boolean;
}

export interface NickWeek extends NickRow {
  /** What the foes drop, if that is not the wanted thing itself, and how many of it for one. */
  farmed: { item: string; slug: string | null; each: number; traders: Trader[] } | null;
  /** What an artisan wants for one, if the thing can be made. */
  made: { gold: number | null; costs: [item: string, amount: number][]; traders: Trader[] } | null;
  /** Somebody sells it for so much gold. */
  sold: { gold: number; traders: Trader[] } | null;
  /** Traders for rare materials have it, for a price that changes. */
  isTraded: boolean;
  droppers: Dropper[];
  farms: FarmOfNick[];
  /** To him, if his place is known. */
  way: WayThere;
  /** Where he stands on the last map of the way. */
  place: Point | null;
  source: string;
  /** Names that the picture of his place can have in the wiki. Only as long as we do not know his place. */
  pictures: string[];
}

/** The key of `places`. */
export const keyOfPlace = (map: number, isTown = false) => `${map}${isTown ? "town" : ""}`;

export const isSolo = ({ party }: Pick<Farm, "party">) => party === 1;
