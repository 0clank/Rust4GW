import { expect, test } from "vitest";
import { planesAt, type Piece } from "./ground";
import { splitAt } from "./portal";
import { beyondOf, isNear, kindOf, unreachable, type Kind } from "./reach";

const box = (left: number, right: number, plane = 0): Piece => ({
  plane, top: 1000, bottom: 0, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});

/** Three pieces in a row from west to east, and a fourth that is linked to none. */
const pieces = new Map([[0, box(0, 2000)], [1, box(2000, 4000)], [2, box(4000, 6000)], [3, box(9000, 9500)]]);
const links: [number, number][] = [[0, 1], [2, 1]];
const exit = { x: 4000, y: 500 };

/** Which of the places in the middle between north and south, given by their `x`, lie on pieces that were found. */
const at = (xs: number[], pieces: ReadonlyMap<number, Piece>, found: ReadonlySet<number>) =>
  xs.filter((x) => [...found].some((place) => planesAt([pieces.get(place)!], x, 500).length > 0));

type Spots = { x: number; y: number; plane?: number }[];
const red = (exits: Spots, from: Spots, on: Map<number, Piece> = pieces, linked = links) => {
  const ground = splitAt(on, linked, exits);
  return at([1000, 3000, 3900, 4100, 5000, 9250], ground.pieces, unreachable(ground, exits, from));
};

test("ground behind an exit, and ground without a way to it, is out of reach", () => {
  expect(red([exit], [{ x: 500, y: 500 }])).toEqual([4100, 5000, 9250]);
  expect(red([exit], [{ x: 5500, y: 500 }])).toEqual([1000, 3000, 3900, 9250]);
});

test("an exit closes only the way it stands in", () => {
  expect(red([{ x: 4000, y: 3000 }], [{ x: 500, y: 500 }])).toEqual([9250]);
});

test("without anybody on the map all of it counts as reachable", () => {
  expect(red([exit], [])).toEqual([]);
});

test("somebody who stands in an exit does not open what is behind it", () => {
  expect(red([exit], [{ x: 500, y: 500 }, { x: 4100, y: 500 }])).toEqual([4100, 5000, 9250]);
  expect(red([exit], [{ x: 4100, y: 500 }])).toEqual([]);
});

test("a trader a little beside the ground counts, somebody far off it does not", () => {
  expect(red([exit], [{ x: 500, y: 1200 }])).toEqual([4100, 5000, 9250]);
  expect(red([exit], [{ x: 500, y: 2000 }])).toEqual([]);
});

test("somebody under a bridge does not open the bridge", () => {
  const both = new Map([[0, box(0, 2000)], [1, box(500, 1500, 3)]]);
  const ground = splitAt(both, [], []);
  expect(unreachable(ground, [], [{ x: 1000, y: 500, plane: 0 }])).toEqual(new Set([1]));
  expect(unreachable(ground, [], [{ x: 1000, y: 500, plane: 3 }])).toEqual(new Set([0]));
});

test("an exit belongs to the ground it stands at", () => {
  expect(isNear([pieces.get(0)!], { x: 2300, y: 500 })).toBe(true);
  expect(isNear([pieces.get(0)!], exit)).toBe(false);
});

/** A town in the west, the land in the middle with an exit to each side, and a neighbour in the east. */
const shared = new Map([[0, box(0, 2000)], [1, box(2000, 8000)], [2, box(8000, 9000)], [3, box(20000, 21000)]]);
const between: [number, number][] = [[0, 1], [1, 2]];
const [west, east] = [{ x: 3000, y: 500 }, { x: 7000, y: 500 }];
const ends = splitAt(shared, between, [west, east]);
/** Where it is red for each map, looked at on both sides of the exits and in the last piece. */
const beyond = (...maps: { id: number; portals: Spots; known?: Spots; kind?: Kind }[]) => {
  const found = beyondOf(maps.map((map) => ({ kind: "land" as Kind, known: [], ...map })), ends, [west, east]);
  return new Map([...found].map(([id, places]) => [id, at([1000, 2900, 3100, 6900, 7100, 8500, 20500], ends.pieces, places)]));
};

test("where nobody is known, the part at all exits of a map belongs to it", () => {
  expect(beyond({ id: 1, portals: [west, east] })).toEqual(new Map([[1, [1000, 2900, 7100, 8500, 20500]]]));
});

test("a town gets the side of its exit that the land does not have", () => {
  const found = beyond({ id: 1, portals: [west], kind: "town" }, { id: 2, portals: [west, east] });
  expect(found.get(1)).toEqual([3100, 6900, 7100, 8500, 20500]);
  expect(found.get(2)).toEqual([1000, 2900, 7100, 8500, 20500]);
});

test("with only one exit the larger side is the land", () => {
  expect(beyond({ id: 1, portals: [{ x: 3100, y: 600 }] }).get(1)).toEqual([1000, 2900, 7100, 8500, 20500]);
});

test("a town that shares its only exit with nobody known can be on both sides", () => {
  expect(beyond({ id: 1, portals: [west], kind: "town" }).get(1)).toEqual([7100, 8500]);
});

test("a quest on the ground of an area can go where the area is", () => {
  // Blood Washes Blood is in Bjora Marches, and no exit is known to be on it
  const found = beyond({ id: 1, portals: [west, east] }, { id: 2, portals: [], kind: "town" });
  expect(found.get(1)).toEqual([1000, 2900, 7100, 8500, 20500]);
  // It can also be on ground that no exit leads to
  expect(found.get(2)).toEqual([1000, 2900, 7100, 8500]);
});

test("places of bosses tell more than the exits, but a single one on wrong ground does not", () => {
  const [there, wrong] = [{ x: 8500, y: 500 }, { x: 5000, y: 500 }];
  expect(beyond({ id: 1, portals: [west, east], known: [there, there, wrong] }).get(1)).toEqual([1000, 2900, 3100, 6900, 20500]);
  expect(beyond({ id: 1, portals: [west, east], known: [there, wrong] }).get(1)).toEqual([1000, 2900, 7100, 8500, 20500]);
});

test("the kind of a map comes from its name and from the wiki", () => {
  expect(kindOf("Zen Daijun Explorable", new Set())).toBe("land");
  expect(kindOf("Zen Daijun", new Set(["Explorable area", "Mission"]))).toBe("mission");
  expect(kindOf("Kinya Province", new Set(["Explorable area"]))).toBe("land");
  expect(kindOf("Ran Musu Gardens", new Set(["null"]))).toBe("town");
});

test("in a mission both sides of the exit can belong to it, and ground without an exit too", () => {
  expect(beyond({ id: 1, portals: [west], kind: "mission" }).get(1)).toEqual([7100, 8500]);
});

test("without a known exit only what lies behind an exit is out of reach", () => {
  expect(beyond({ id: 1, portals: [] }).get(1)).toEqual([1000, 2900, 7100, 8500]);
});
