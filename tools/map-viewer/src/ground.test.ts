import { expect, test } from "vitest";
import { middle, planesAt, walls, type Piece } from "./ground";

const box = (left: number, right: number, bottom: number, top: number, plane = 0): Piece => ({
  plane, top, bottom, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});

const length = (lines: ReturnType<typeof walls>) =>
  lines.reduce((sum, l) => sum + Math.hypot(l.x2 - l.x1, l.y2 - l.y1), 0);

test("a piece alone has walls all around", () => {
  expect(length(walls(new Map([[0, box(0, 100, 0, 50)]]), []))).toBe(300);
});

test("the way to a linked piece is open only as wide as both touch", () => {
  const pieces = new Map([[0, box(0, 100, 0, 50)], [1, box(40, 60, 50, 90)]]);
  const found = walls(pieces, [[0, 1]]);
  // 300 around the first and 120 around the second, without 20 on each side of the opening
  expect(length(found)).toBe(380);
  expect(found.some((l) => l.y1 === 50 && l.y2 === 50 && l.x1 < 60 && l.x2 > 40)).toBe(false);
});

test("pieces that touch without a link stay apart", () => {
  const pieces = new Map([[0, box(0, 100, 0, 50)], [1, box(0, 100, 50, 90)]]);
  expect(length(walls(pieces, []))).toBe(300 + 280);
});

test("a bridge is open to the ground beside it", () => {
  const pieces = new Map([[0, box(0, 100, 0, 50)], [1, box(100, 200, 0, 50, 3)]]);
  expect(length(walls(pieces, [[0, 1]]))).toBe(600 - 100);
});

test("a point has all levels that are over each other, and none beside slanted walls", () => {
  const slanted: Piece = { ...box(0, 100, 0, 100), topLeft: 50 };
  const pieces = [box(0, 100, 0, 50, 2), slanted];
  expect(planesAt(pieces, 80, 25)).toEqual([0, 2]);
  expect(planesAt(pieces, 40, 90)).toEqual([]);
});

test("the middle of a few pieces lies where most of the ground is", () => {
  expect(middle([box(0, 300, 0, 100), box(300, 400, 0, 100)])).toEqual({ x: 200, y: 50 });
  expect(middle([])).toBeUndefined();
});
