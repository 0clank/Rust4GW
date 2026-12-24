import { expect, test } from "vitest";
import type { Piece } from "./ground";
import { isNear, outsideLargest, unreachable } from "./reach";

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

test("where nobody is known, the largest part within the exits is the map", () => {
  expect(outsideLargest(pieces, links, [exit])).toEqual(new Set([2, 3]));
});
