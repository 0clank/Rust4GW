// All maps of a continent beside each other. Its X and Y have the size of those of a map, and are counted from the
// north-west corner of the game's map of the continent.

import type { Landscape } from "./landscape";
import type { Point } from "./world";

/** So long is one unit of the map of a continent in units of a map. */
const UNIT = 96;

export interface Continent {
  /** As the game counts them */
  number: number;
  /** At the end of the address */
  key: string;
  name: string;
  /** As the list of the bosses calls it */
  bosses: string;
}

/** Those that players know. The game has one more, with the maps of Ascalon before the Searing and some that nobody can visit. */
export const CONTINENTS: Continent[] = [
  { number: 0, key: "tyria", name: "Tyria", bosses: "Tyria" },
  { number: 2, key: "cantha", name: "Cantha", bosses: "Cantha" },
  { number: 4, key: "elona", name: "Elona", bosses: "Elona" },
  { number: 5, key: "torment", name: "Realm of Torment", bosses: "Realm of Torment" },
  { number: 3, key: "mists", name: "Battle Isles", bosses: "The Mists" },
];

/** The place of one landscape on the continent. `x` and `y` are its middle. */
export interface Area extends Point {
  /** The file of the game with its ground */
  landscape: number;
  /** All maps with this ground, such as a town and the land around it */
  maps: { id: number; name: string }[];
  /** What to add to the X and Y of the map */
  east: number;
  north: number;
  width: number;
  height: number;
  /** Who stands on one of these maps, by its own X and Y. The marks of a neighbour can lie in this area too */
  people: (Point & { plane: number })[];
  /** Missing until it is unpacked */
  land?: Landscape;
  /** The pieces that one probably cannot reach */
  beyond: Set<number>;
}

/** A row of the table map_place. */
export interface Placed {
  left: number;
  top: number;
  west: number;
  south: number;
  east: number;
  north: number;
}

/** Where a map lies, from the formula at the table map_place. */
export function areaOf(landscape: number, maps: Area["maps"], at: Placed): Area {
  const [east, north] = [UNIT * at.left - at.west, -UNIT * (at.top + 1) - at.north];
  return {
    landscape,
    maps,
    east,
    north,
    x: east + (at.west + at.east) / 2,
    y: north + (at.south + at.north) / 2,
    width: at.east - at.west,
    height: at.north - at.south,
    people: [],
    beyond: new Set(),
  };
}

/** A point of the game's map of the continent, whose y grows to the south. */
export const onContinent = (x: number, y: number): Point => ({ x: UNIT * x, y: -UNIT * y });

export const isIn = (area: Area, at: Point) =>
  Math.abs(at.x - area.x) <= area.width / 2 && Math.abs(at.y - area.y) <= area.height / 2;

/** The X and Y that a bot uses on the maps of the area. */
export const inMap = (area: Area, at: Point): Point => ({ x: at.x - area.east, y: at.y - area.north });
