import { expect, test } from "vitest";
import { filled, stepsTo } from "../server/continent-land";

test("the way to the nearest ground on which one can walk goes along rows and columns", () => {
  const marked = new Uint8Array(12);
  marked[5] = 1;
  expect([...stepsTo(marked, 4)]).toEqual([2, 1, 2, 3, 1, 0, 1, 2, 2, 1, 2, 3]);
});

test("the land between two maps goes evenly from one height to the other, and what is known stays", () => {
  const [sums, weights] = [new Float64Array(5), new Float64Array(5)];
  [sums[0], weights[0]] = [200, 2];
  [sums[4], weights[4]] = [500, 1];
  const heights = filled({ columns: 5, rows: 1, sums, weights });
  expect([heights[0], heights[4]]).toEqual([100, 500]);
  expect(heights[1]).toBeCloseTo(200, 0);
  expect(heights[2]).toBeCloseTo(300, 0);
  expect(heights[3]).toBeCloseTo(400, 0);
});
