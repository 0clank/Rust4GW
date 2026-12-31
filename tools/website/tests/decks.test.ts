import { expect, test } from "vitest";
import { BOX, type Stage } from "../src/cinema/film";
import { Land } from "../src/cinema/land";

type Around = { x: number; z: number; length: number; width?: number; height: number };

/** Land that is 0 high in the west and rises to `east`, and between x 192 and 1152 a deck on plane 1, from y 0 to 384, that leads from one to the other. */
const deck = (east: number, boxes: Around[]) =>
  new Land({
    region: null, west: 0, north: 384, columns: 8,
    // Each number is the difference to the one before it: only the last two columns are high
    terrain: [0, 0, 0].flatMap(() => [0, 0, 0, 0, 0, 0, east, 0]),
    pieces: [[0, 384, 0, 192, 0, 0, 192], [1, 384, 192, 1_152, 0, 192, 1_152], [0, 384, 1_152, 1_344, 0, 1_152, 1_344]],
    links: [[0, 1], [1, 2]],
    boxes: boxes.flatMap(({ x, z, length, width = 600, height }) => BOX.map((it) => ({ x, y: 192, z, length, width, height, yaw: 0, pitch: 0, roll: 0 })[it])),
  } as unknown as Stage);
const heights = (land: Land, ...all: number[]) => all.map((x) => Math.round(land.heightAt(x, 200, 1)));

test("a stair is as high as its steps, and not as the wall over it", () => {
  const steps = [0, 1, 2, 3, 4].map((step) => ({ x: 288 + step * 192, z: 20 + step * 40, length: 192, height: 40 }));
  const land = deck(200, [...steps, { x: 672, z: 200, length: 60, height: 400 }]);
  expect(heights(land, 290, 480, 670, 860, 1_060)).toEqual([40, 80, 120, 160, 200]);
});

test("where no box is known, a bridge goes evenly from one end to the other", () => {
  const land = deck(240, []);
  for (const [x, height] of [[432, 60], [672, 120], [912, 180]] as const) expect(Math.abs(heights(land, x)[0]! - height)).toBeLessThan(15);
});

test("nobody stands inside of a platform, or between two that are on top of each other", () => {
  // One that is 40 high, and on it a smaller one with a gap of 20 below it
  const land = deck(0, [{ x: 672, z: 20, length: 960, height: 40 }, { x: 672, z: 100, length: 400, height: 80 }]);
  expect(heights(land, 300, 672, 1_050)).toEqual([40, 140, 40]);
  // Beside its wall it does not rise yet
  expect(heights(land, 465, 480)).toEqual([40, 140]);
});

test("a roof high over a bridge is not what one stands on", () => {
  expect(heights(deck(0, [{ x: 672, z: 330, length: 600, height: 60 }]), 672)).toEqual([0]);
});
