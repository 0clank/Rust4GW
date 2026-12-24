import { expect, test } from "vitest";
import type { Piece } from "./ground";
import { beyondOf, isNear, kindOf, unreachable, type Kind } from "./reach";

const box = (left: number, right: number, plane = 0): Piece => ({
  plane, top: 1000, bottom: 0, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});

/** Three pieces in a row from west to east, and a fourth that is linked to none. */
const pieces = new Map([[0, box(0, 2000)], [1, box(2000, 4000)], [2, box(4000, 6000)], [3, box(9000, 9500)]]);
const links: [number, number][] = [[0, 1], [2, 1]];
const exit = { x: 4000, y: 500 };

test("ground behind an exit, and ground without a way to it, is out of reach", () => {
  expect(unreachable(pieces, links, [exit], [{ x: 500, y: 500 }])).toEqual(new Set([2, 3]));
  expect(unreachable(pieces, links, [exit], [{ x: 5500, y: 500 }])).toEqual(new Set([0, 1, 3]));
});

test("an exit closes only the way it stands in", () => {
  expect(unreachable(pieces, links, [{ x: 4000, y: 3000 }], [{ x: 500, y: 500 }])).toEqual(new Set([3]));
});

test("without anybody on the map all of it counts as reachable", () => {
  expect(unreachable(pieces, links, [exit], [])).toEqual(new Set());
});

test("somebody who stands in an exit does not open what is behind it", () => {
  expect(unreachable(pieces, links, [exit], [{ x: 500, y: 500 }, { x: 4100, y: 500 }])).toEqual(new Set([2, 3]));
  expect(unreachable(pieces, links, [exit], [{ x: 4100, y: 500 }])).toEqual(new Set());
});

test("a trader a little beside the ground counts, somebody far off it does not", () => {
  expect(unreachable(pieces, links, [exit], [{ x: 500, y: 1200 }])).toEqual(new Set([2, 3]));
  expect(unreachable(pieces, links, [exit], [{ x: 500, y: 2000 }])).toEqual(new Set());
});

test("somebody under a bridge does not open the bridge", () => {
  const both = new Map([[0, box(0, 2000)], [1, box(500, 1500, 3)]]);
  expect(unreachable(both, [], [], [{ x: 1000, y: 500, plane: 0 }])).toEqual(new Set([1]));
  expect(unreachable(both, [], [], [{ x: 1000, y: 500, plane: 3 }])).toEqual(new Set([0]));
});

test("an exit belongs to the ground it stands at", () => {
  expect(isNear([pieces.get(0)!], { x: 2300, y: 500 })).toBe(true);
  expect(isNear([pieces.get(0)!], exit)).toBe(false);
});

/** A town in the west, the land in the middle with an exit to each side, and a neighbour in the east. */
const shared = new Map([[0, box(0, 2000)], [1, box(2000, 8000)], [2, box(8000, 9000)], [3, box(20000, 21000)]]);
const between: [number, number][] = [[0, 1], [1, 2]];
const [west, east] = [{ x: 3000, y: 500 }, { x: 7000, y: 500 }];
const beyond = (...maps: { id: number; portals: { x: number; y: number }[]; kind?: Kind }[]) =>
  beyondOf(maps.map((map) => ({ kind: "land" as Kind, ...map })), shared, between, [west, east]);

test("where nobody is known, the part at all exits of a map belongs to it", () => {
  expect(beyond({ id: 1, portals: [west, east] })).toEqual(new Map([[1, new Set([0, 2, 3])]]));
});

test("a town gets the side of its exit that the land does not have", () => {
  const found = beyond({ id: 1, portals: [west], kind: "town" }, { id: 2, portals: [west, east] });
  expect(found.get(1)).toEqual(new Set([1, 2, 3]));
  expect(found.get(2)).toEqual(new Set([0, 2, 3]));
});

test("with only one exit the larger side is the land", () => {
  expect(beyond({ id: 1, portals: [{ x: 3100, y: 600 }] }).get(1)).toEqual(new Set([0, 2, 3]));
});

test("a town that shares its only exit with nobody known can be on both sides", () => {
  expect(beyond({ id: 1, portals: [west], kind: "town" }).get(1)).toEqual(new Set([2]));
});

test("the kind of a map comes from its name and from the wiki", () => {
  expect(kindOf("Zen Daijun Explorable", new Set())).toBe("land");
  expect(kindOf("Zen Daijun", new Set(["Explorable area", "Mission"]))).toBe("mission");
  expect(kindOf("Kinya Province", new Set(["Explorable area"]))).toBe("land");
  expect(kindOf("Ran Musu Gardens", new Set(["null"]))).toBe("town");
});

test("in a mission both sides of the exit can belong to it, and ground without an exit too", () => {
  expect(beyond({ id: 1, portals: [west], kind: "mission" }).get(1)).toEqual(new Set([2]));
});

test("without a known exit only what lies behind an exit is out of reach", () => {
  expect(beyond({ id: 1, portals: [] }).get(1)).toEqual(new Set([0, 2]));
});
