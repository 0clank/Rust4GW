import { describe, expect, test } from "vitest";
import { floorOf } from "../server/outline";
import { gridFrom, gridOf as readFloor, isGround, until, wayBetween, type Grid } from "../src/route-planner/path";
import type { Point } from "../src/route-planner/way";

/** Each letter is a square of 100, and the first line is in the south. */
const gridOf = (...lines: string[]): Grid =>
  gridFrom((column, row) => lines[row]?.[column] === ".", { west: 1_000, south: -500, size: 100, columns: lines[0]!.length, rows: lines.length });
const at = (column: number, row: number): Point => [1_050 + 100 * column, -450 + 100 * row];

const HALL = gridOf(
  "...........",
  "...........",
  "...........",
  "...........",
  "...........",
);
/** One can only get to the other side at the top. */
const WALL = gridOf(
  ".....#.....",
  ".....#.....",
  ".....#.....",
  ".....#.....",
  "...........",
  "...........",
  "...........",
);

describe("the way on foot", () => {
  test("goes straight to where one clicks if nothing is in between", () => {
    expect(wayBetween(HALL, at(1, 2), [1_987, -231])).toEqual([[1_987, -231]]);
  });

  test("goes around a wall, and never through it", () => {
    const way = wayBetween(WALL, at(2, 1), at(8, 1))!;
    expect(way.length).toBeGreaterThan(1);
    expect(way.at(-1)).toEqual(at(8, 1));
    // The wall ends at row 3
    expect(Math.max(...way.map(([, y]) => y))).toBeGreaterThanOrEqual(at(5, 4)[1]);
    const all = [at(2, 1), ...way];
    for (const [index, [toX, toY]] of way.entries()) {
      const [x, y] = all[index]!;
      for (let part = 0; part <= 1; part += 0.01) {
        const [column, row] = [Math.floor((x + (toX - x) * part - 1_000) / 100), Math.floor((y + (toY - y) * part + 500) / 100)];
        expect(column === 5 && row < 4, `${column} ${row}`).toBe(false);
      }
    }
  });

  test("ends beside a wall that somebody clicks on", () => {
    const [x, y] = wayBetween(WALL, at(2, 1), at(5, 1))!.at(-1)!;
    expect([Math.abs(x - at(5, 1)[0]), y]).toEqual([100, at(5, 1)[1]]);
  });

  test("is found at once on a large map", () => {
    // A wall in every fourth column, open at the top and at the bottom in turns
    const isGround = (column: number, row: number) => column % 8 !== 4 || (column % 16 === 4 ? row > 290 : row < 10);
    const large = gridFrom(isGround, { west: 0, south: 0, size: 60, columns: 300, rows: 300 });
    const began = performance.now();
    const way = wayBetween(large, [30, 9_000], [17_900, 9_000])!;
    expect(way.length).toBeGreaterThan(37);
    // It is about 0.05 s
    expect(performance.now() - began).toBeLessThan(2_000);
  });

  test("is nothing if there is none", () => {
    const parted = gridOf(".....#.....", ".....#.....", ".....#.....");
    expect(wayBetween(parted, at(1, 1), at(9, 1))).toBeNull();
    // Far away from the map
    expect(wayBetween(HALL, at(1, 1), [90_000, 0])).toBeNull();
    expect([isGround(HALL, [90_000, 0]), isGround(HALL, at(1, 1))]).toEqual([false, true]);
  });
});

describe("a way that ends before the foes", () => {
  test("stops so far away from them", () => {
    expect(until([0, 0], [[1_000, 0], [1_000, 2_000]], 1_200)).toEqual([[1_000, 0], [1_000, 800]]);
    // The distance is in a straight line, also around a corner
    expect(until([0, 0], [[3_000, 0]], 1_200)).toEqual([[1_800, 0]]);
  });

  test("is nothing if one is close already", () => {
    expect(until([0, 0], [[500, 0], [500, 500]], 1_200)).toEqual([]);
  });
});

describe("the floor that the server makes of the ground", () => {
  // Two rooms of 300 by 300 with a wall of 60 between them: the pieces are as wide at the top as at the bottom
  const piece = (left: number, right: number) => ({ plane: 0, top: 300, topLeft: left, topRight: right, bottom: 0, bottomLeft: left, bottomRight: right });

  test("is ground where a piece is, and nothing between them", () => {
    const floor = floorOf([piece(0, 300), piece(360, 660)], 60);
    expect([floor.west, floor.south, floor.columns, floor.rows]).toEqual([0, 0, 11, 5]);
    // Each row has five squares of ground, one of wall and five of ground, so the ends of two rows touch
    expect(floor.runs).toEqual([0, 5, 1, 10, 1, 10, 1, 10, 1, 10, 1, 5]);
    expect(wayBetween(readFloor(floor), [150, 150], [500, 150])).toBeNull();
    expect(wayBetween(readFloor(floor), [30, 30], [270, 270])).toEqual([[270, 270]]);
  });
});
