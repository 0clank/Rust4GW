import { expect, test } from "vitest";
import { Camera } from "./camera";
import type { Piece } from "./ground";
import { CORNER, Relief } from "./relief";

const box = (left: number, right: number, bottom: number, top: number, plane = 0): Piece => ({
  plane, top, bottom, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});

/** It rises from 0 in the west to 100 in the east, and is 40 higher in the south. */
const slope = { columns: 3, all: [0, 50, 100, 40, 90, 140] };

test("between the recorded points the height goes evenly from one to the next", () => {
  const relief = new Relief(new Map([[0, box(0, 200, 0, 100)]]), [], new Map([[0, slope]]));
  expect(relief.heightAt(0, 100)).toBe(0);
  expect(relief.heightAt(200, 0)).toBe(140);
  expect(relief.heightAt(50, 50)).toBe(45);
  expect(relief.heightAt(250, 50)).toBeUndefined();
});

test("a bridge has its own height above the ground", () => {
  const pieces = new Map([[0, box(0, 200, 0, 200)], [1, box(50, 150, 50, 150, 3)]]);
  const flat = (height: number) => ({ columns: 2, all: [height, height, height, height] });
  const relief = new Relief(pieces, [], new Map([[0, flat(10)], [1, flat(300)]]));
  expect(relief.heightAt(100, 100, 0)).toBe(10);
  expect(relief.heightAt(100, 100, 3)).toBe(300);
  // The one that is seen from above
  expect(relief.heightAt(100, 100)).toBe(300);
  // A mark a little beside the ground stands as high as the ground there
  expect(relief.heightNear(210, 100)).toBe(10);
});

test("pieces without a height take that of the pieces they are linked to", () => {
  const pieces = new Map([[0, box(0, 100, 0, 100)], [1, box(100, 200, 0, 100)], [2, box(200, 300, 0, 100)]]);
  const heights = new Map([[0, { columns: 2, all: [70, 70, null, 70] }], [1, { columns: 2, all: [null, null, null, null] }]]);
  const relief = new Relief(pieces, [[0, 1], [2, 1]], heights);
  expect([relief.heightAt(10, 10), relief.heightAt(150, 50), relief.heightAt(250, 50)]).toEqual([70, 70, 70]);
  expect(relief.triangles.every(Number.isFinite)).toBe(true);
});

test("a bridge without heights leads from one side to the other", () => {
  // The bridge is two pieces, from ground at 0 up to ground at 400
  const pieces = new Map([[0, box(0, 100, 0, 100)], [1, box(100, 300, 0, 100, 2)], [2, box(300, 500, 0, 100, 2)], [3, box(500, 600, 0, 100)]]);
  const flat = (height: number | null) => ({ columns: 2, all: [height, height, height, height] });
  const relief = new Relief(pieces, [[0, 1], [1, 2], [2, 3]], new Map([[0, flat(0)], [1, flat(null)], [2, flat(null)], [3, flat(400)]]));
  const way = [105, 200, 300, 400, 495].map((x) => relief.heightAt(x, 50)!);
  expect(way).toEqual([...way].sort((a, b) => a - b));
  expect(way[0]).toBeLessThan(40);
  expect(way[2]).toBeGreaterThan(150);
  expect(way[2]).toBeLessThan(250);
  expect(way[4]).toBeGreaterThan(360);
});

test("a slope is lit differently than flat ground", () => {
  const light = (all: number[]) => new Relief(new Map([[0, box(0, 100, 0, 100)]]), [], new Map([[0, { columns: 2, all }]])).triangles[CORNER - 2];
  expect(light([0, 80, 0, 80])).toBeGreaterThan(light([0, 0, 0, 0])!);
  expect(light([80, 0, 80, 0])).toBeLessThan(light([0, 0, 0, 0])!);
});

test("a click in 3D finds the point that is drawn there", () => {
  const camera = new Camera();
  camera.rotate(0.7, -0.3);
  camera.look([1000, 2000, 50], 0.2, 800, 600);
  // The point it looks at is in the middle
  const middle = camera.toScreen([1000, 2000, 50])!;
  expect(middle[0]).toBeCloseTo(400);
  expect(middle[1]).toBeCloseTo(300);
  const [x, y] = camera.toScreen([1300, 2500, 120])!;
  const found = camera.toMap(x, y, 120)!;
  expect(found.x).toBeCloseTo(1300);
  expect(found.y).toBeCloseTo(2500);
});

test("north is up until the map is turned, and higher points are drawn higher", () => {
  const camera = new Camera();
  camera.look([0, 0, 0], 0.2, 800, 600);
  expect(camera.toScreen([0, 500, 0])![1]).toBeLessThan(300);
  expect(camera.toScreen([500, 0, 0])![0]).toBeGreaterThan(400);
  expect(camera.toScreen([0, 0, 100])![1]).toBeLessThan(300);
  // Above the horizon there is no ground
  camera.rotate(0, -2);
  camera.look([0, 0, 0], 0.2, 800, 600);
  expect(camera.toMap(400, -300, 0)).toBeUndefined();
});

test("ground out of reach comes last, so that it can be left out", () => {
  const pieces = new Map([[0, box(0, 100, 0, 100)], [1, box(100, 200, 0, 100)]]);
  const flat = { columns: 2, all: [0, 0, 0, 0] };
  const relief = new Relief(pieces, [[0, 1]], new Map([[0, flat], [1, flat]]), new Set([0]));
  const xs = (all: Float32Array, size: number) => Array.from(all).filter((_, i) => i % size === 0);
  const { triangles, edges } = relief.reachable;
  // The strip along the edge reaches 35 over it
  expect(Math.min(...xs(relief.triangles.subarray(0, triangles), CORNER))).toBe(65);
  expect(Math.max(...xs(relief.triangles.subarray(triangles), CORNER))).toBe(135);
  expect(Math.min(...xs(relief.edges.subarray(0, edges), 3))).toBe(100);
  expect(Math.max(...xs(relief.edges.subarray(edges), 3))).toBe(100);
});
