import { expect, test } from "vitest";
import { BOX, type Stage } from "../src/cinema/film";
import { Land } from "../src/cinema/land";
import { onGround } from "../src/deep/view";

/** Flat ground on which one can walk in the west and in the east, and a bridge between them on plane 1, whose top is a box 200 high. */
const SIDE = 5;
const stage = (): Stage => ({
  region: null, west: 0, north: 768, columns: SIDE, terrain: Array.from({ length: SIDE * SIDE }, () => 0),
  pieces: [[0, 768, 0, 200, 0, 0, 200], [0, 768, 568, 768, 0, 568, 768], [1, 480, 200, 568, 288, 200, 568]],
  links: [],
  boxes: BOX.map((it) => ({ x: 384, y: 384, z: 100, length: 368, width: 192, height: 200, yaw: 0, pitch: 0, roll: 0 })[it]),
} as unknown as Stage);

test("a line on a map goes over a bridge, and behind it on the ground again", () => {
  const way = onGround(new Land(stage()), [[20, 384], [750, 384]]);
  const at = (x: number) => way.reduce((a, b) => (Math.abs(b[0] - x) < Math.abs(a[0] - x) ? b : a))[2];
  expect(at(40)).toBeLessThan(20);
  expect(at(384)).toBeGreaterThan(195);
  expect(at(740)).toBeLessThan(20);
});

test("a click in 3D means the ground that is seen there: a bridge hides what is under it", () => {
  const land = new Land(stage());
  const down = (x: number) => land.seenFrom([x, 384, 2_000], [0, 0, -1], 5_000)!;
  expect(down(384)[2]).toBeCloseTo(200, 0);
  expect(down(100)[2]).toBeCloseTo(0, 0);
  // A look over the land meets nothing
  expect(land.seenFrom([0, 384, 2_000], [1, 0, 0], 5_000)).toBeNull();
});

test("a line on a stair does not jump on the wall beside it", () => {
  const { boxes, ...own } = stage();
  // Low walls over the middle of the bridge, 150 above it
  const wall = BOX.map((it) => ({ x: 384, y: 384, z: 175, length: 60, width: 192, height: 350, yaw: 0, pitch: 0, roll: 0 })[it]);
  const way = onGround(new Land({ ...own, boxes: [...boxes, ...wall] }), [[20, 384], [750, 384]]);
  expect(Math.max(...way.map((it) => it[2]))).toBeLessThan(210);
});
