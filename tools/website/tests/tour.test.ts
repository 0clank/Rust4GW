import { expect, test } from "vitest";
import { shortestTour } from "../src/database/tour";

const at = (...maps: number[]) => maps.map((map) => ({ map, cost: 0 }));
const sorted = (all: readonly (readonly { map: number; cost: number }[])[]) => shortestTour(all).sort((a, b) => a - b);

test("a tour has as few maps as possible, also where the map with the most is the wrong one", () => {
  // Map 1 has four of the six, and then two more maps are needed. Maps 2 and 3 have all of them
  expect(sorted([at(1, 2), at(1, 2), at(2), at(1, 3), at(1, 3), at(3)])).toEqual([2, 3]);
});

test("of tours with as many maps, the one where all is always there is the best", () => {
  expect(shortestTour([[{ map: 1, cost: 3 }, { map: 2, cost: 0 }]])).toEqual([2]);
  // Going to one map for both is still better than a second map
  expect(shortestTour([[{ map: 1, cost: 3 }, { map: 2, cost: 0 }], at(1)])).toEqual([1]);
});

test("what is nowhere does not stop the tour", () => {
  expect(shortestTour([[], at(4)])).toEqual([4]);
  expect(shortestTour([])).toEqual([]);
});

test("a tour for all elite skills is there at once", () => {
  const many = Array.from({ length: 300 }, (_, it) => at(it % 90, (it * 7) % 90, (it * 13) % 90));
  const maps = new Set(shortestTour(many));
  expect(many.every((offers) => offers.some((it) => maps.has(it.map)))).toBe(true);
});
