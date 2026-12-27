import { expect, test } from "vitest";
import { outlineOf } from "../src/build-editor/outline";

test("no line is drawn where one piece of ground goes on in the next one", () => {
  // The upper one lies on the left half of the lower one, and the lower one goes on to the right
  const upper = [100, 0, 100, 0, 0, 100] as [number, number, number, number, number, number];
  const lower = [0, 50, 150, -100, 50, 150] as typeof upper;
  const level = outlineOf([lower, upper]).filter((it) => it.y1 === 0 && it.y2 === 0);
  const ends = level.map((it) => [it.x1, it.x2].sort((a, b) => a - b));
  expect(ends.sort(([a], [b]) => a! - b!)).toEqual([[0, 50], [100, 150]]);
});

test("a bridge has its edges where it crosses the ground", () => {
  const ground = [1_000, 0, 1_000, 0, 0, 1_000] as [number, number, number, number, number, number];
  const bridge = [600, -500, 1_500, 400, -500, 1_500] as typeof ground;
  expect(outlineOf([ground, bridge])).toHaveLength(8);
});
