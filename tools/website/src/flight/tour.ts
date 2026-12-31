// Guided tours of the missions: a short film from start to end that tells where to go, which doors there are and who waits behind them.

import type { Point } from "../route-planner/way";
import type { Stop } from "./flight";

/** `all`: somebody has written down what matters. `way`: the way of our bot with its steps. `land`: nobody has recorded a way. */
export type Known = "all" | "way" | "land" | "nothing";

/** In minutes, for the mission in normal and in hard mode if they are not the same. */
export interface Times {
  master: number;
  expert: number;
}

/** What somebody has written for the tour of a mission. */
export interface Told {
  party: number;
  times?: { normal: Times; hard?: Times };
  /** In the order in which one comes to them. */
  stops: Stop[];
  /** Where they stand in the recordings, if the database does not know them or only about where they are. */
  bosses?: Named[];
  /** The way of our bot is worked out with the doors as they are at the start. Where it goes around one that is open by then, this is the
   *  way through it: from a place of the way to a later one. */
  through?: Point[];
}

/** The way with a piece of it exchanged, from the place where `through` begins to where it ends. */
export function goingThrough(line: readonly Point[], through: readonly Point[]): Point[] {
  const nearest = ([x, y]: Point, from: number) => {
    const all = line.slice(from).map((it) => Math.hypot(it[0] - x, it[1] - y));
    return from + all.indexOf(Math.min(...all));
  };
  const [first, last] = [through[0], through.at(-1)];
  if (!first || !last) return [...line];
  const from = nearest(first, 0);
  return [...line.slice(0, from), ...through, ...line.slice(nearest(last, from) + 1)];
}

/** A name on the map that belongs to no stop. */
export interface Named {
  name: string;
  at: Point;
  profession: string | null;
  /** Who is not always there. */
  onlyIf?: string;
}

/** One map of a mission. */
export interface TourLeg {
  map: number;
  region: string | null;
  lines: Point[][];
  stops: Stop[];
  bosses: Named[];
}

export interface Tour extends Pick<Told, "times"> {
  slug: string;
  name: string;
  campaign: string;
  known: Known;
  party?: number;
  legs: TourLeg[];
  /** As the wiki has them. */
  tasks: string[];
  source: string | null;
}

/** A row of the list of tours. */
export type TourRow = Pick<Tour, "slug" | "name" | "campaign" | "known"> & { stops: number; bosses: number };
