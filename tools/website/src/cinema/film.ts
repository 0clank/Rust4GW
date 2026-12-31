// Films of simulated runs: what is in one. Everybody can watch them, and the browser of the viewer plays the run: link.ts

import type { SideOf } from "../build-editor/events";
import type { Run } from "../build-editor/runs";
import type { Mode, Team } from "../build-editor/team";

/** The first films were kept on the server, when the cinema was only for admins. Who made them was told that nobody else can see them, so
 *  it stays like that. The server asks here as well. */
export const mayOpenKept = (who: { isAdmin: boolean } | null | undefined): boolean => who?.isAdmin === true;

/** Somebody who was there. See crates/gw-simulate/src/film.rs. Times are in milliseconds since the start. */
export interface Somebody {
  /** As in the details of the run. */
  id: number;
  side: SideOf | "people";
  name: string | null;
  model: number;
  level: number;
  /** The number of the game, 0 if nobody knows it. */
  profession: number;
  boss: boolean;
  /** Who has called or raised it, and with which skill. */
  by: number | null;
  skill: number | null;
  /** In between it walked straight, and after the last one it stayed. */
  way: [t: number, x: number, y: number, plane: number][];
  /** Percent from that time on. */
  health: [t: number, percent: number][];
  /** From then on it was not there any more. */
  gone: number | null;
}

/** What the simulation adds to a run for a film. */
export interface Filmed {
  is: "film";
  seed: number;
  who: Somebody[];
  /** All that are closed at first come at the time at which the party came to the map. */
  doors: [t: number, plane: number, isClosed: boolean][];
  shots: [t: number, by: number, target: number, x: number, y: number, flies: number][];
}

/** Goes up when an older page could not show the file any more. */
export const FORMAT = 1;

/** What the player shows. */
export interface Film {
  format: typeof FORMAT;
  /** "Vizunah Square". */
  name: string;
  team: Team;
  run: Run;
  film: Filmed;
}

/** A film that the server has kept. */
export interface FilmInList {
  id: string;
  name: string;
  map: number;
  mode: Mode;
  team: string;
  isSuccess: boolean;
  /** "Lost, because Master Togo died". */
  end: string;
  /** Of the run, until it was over. */
  seconds: number;
  /** Bytes, packed. */
  size: number;
  /** Who has made it, and when. */
  by: string;
  madeAt: number;
}

export const FILMS = "/api/films";
export const fileOf = (id: string) => `${FILMS}/${id}`;
/** The land of a map, a [`Stage`]. Everybody may have it. The outpost of a mission that has another ground is `outpost-214`. */
export const stageOf = (map: number | string) => `/land/${map}`;
export const pageOf = (id: string) => `/cinema/${id}`;

/** The land of a map with all that stands on it. More is higher. */
export interface Stage {
  map: number;
  /** "Kaineng City". It decides about the colors. */
  region: string | null;
  /** Only of a continent: the edges of all its maps, with their regions if these are known. */
  regions?: [name: string | null, west: number, south: number, east: number, north: number][];
  west: number;
  north: number;
  /** Points in a row, which are `step` apart. */
  columns: number;
  /** Only of a continent. That of a map is `STEP`: map-viewer/landscape.ts */
  step?: number;
  /** Rows from north to south, each from west to east. Each number is the difference to the one before in its row. */
  terrain: number[];
  /** Where one can walk. */
  pieces: [plane: number, top: number, topLeft: number, topRight: number, bottom: number, bottomLeft: number, bottomRight: number][];
  /** Between which of the pieces, by their places in that list. */
  links: [number, number][];
  /** Walls, rocks and the like, nine numbers for each: `BOX`. */
  boxes: number[];
}
/** The middle, the whole size, and the turns in degrees: world/props.db says how they are meant. */
export const BOX = ["x", "y", "z", "length", "width", "height", "yaw", "pitch", "roll"] as const;
