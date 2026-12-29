import { expect, test } from "vitest";
import { readWays } from "./ways";

test("an exit leads there and back", () => {
  expect(readWays("# map x y map x y\n17 100 -200 18 300 400\n\n")).toEqual([
    { from: 17, to: 18, x: 100, y: -200, there: [300, 400], isGate: false },
    { from: 18, to: 17, x: 300, y: 400, there: [100, -200], isGate: false },
  ]);
});

test("a gate is at the same place on both maps", () => {
  expect(readWays("249 5 6 238 5 6").map(({ isGate }) => isGate)).toEqual([true, true]);
});
