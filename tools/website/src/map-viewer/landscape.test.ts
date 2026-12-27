import { expect, test } from "vitest";
import { areaOf, inMap, isIn, onContinent } from "./continent";
import { heightAt, heightsOf, unpack } from "./landscape";

async function zip(numbers: ArrayBufferView<ArrayBuffer>): Promise<Uint8Array> {
  const stream = new Blob([numbers]).stream().pipeThrough(new CompressionStream("deflate"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/** Two pieces, the second one a bridge, a link and an exit, as world/ground.db has them. Each list holds the steps from one number to the next. */
const packed = async () => ({
  west: 1000,
  north: 2000,
  columns: 2,
  ground: await zip(new Int32Array([
    2, 1, 1, // pieces, links, exits
    0, 3, // plane 0 and 3
    2000, -100, // top 2000 and 1900
    1000, 50, 1192, 0, // left and right above
    1808, 0, // bottom
    1000, 50, 1192, 0, // left and right below
    0, 1, // from piece 0 to 1
    1100, 1850, // exit
  ])),
  // 100 and 300 in the north, -50 and 50 in the south
  terrain: await zip(new Int16Array([100, 200, -50, 100])),
});

test("unpacks ground and heights", async () => {
  const land = await unpack(await packed());
  expect([...land.pieces]).toEqual([
    [0, { plane: 0, top: 2000, topLeft: 1000, topRight: 1192, bottom: 1808, bottomLeft: 1000, bottomRight: 1192 }],
    [1, { plane: 3, top: 1900, topLeft: 1050, topRight: 1192, bottom: 1808, bottomLeft: 1050, bottomRight: 1192 }],
  ]);
  expect(land.links).toEqual([[0, 1]]);
  expect(land.exits).toEqual([{ x: 1100, y: 1850 }]);
  expect(land.terrain).toEqual({ columns: 2, rows: 2, heights: new Int16Array([100, 300, -50, 50]) });
});

test("the terrain slopes evenly between its points and goes on at its edge", async () => {
  const land = await unpack(await packed());
  expect(heightAt(land, 1096, 2000)).toBe(200);
  expect(heightAt(land, 1096, 1904)).toBe(100);
  expect(heightAt(land, 0, 5000)).toBe(100);
});

test("only ground on the terrain gets its heights, not a bridge over it", async () => {
  expect([...heightsOf(await unpack(await packed()))]).toEqual([[0, { columns: 2, all: [100, 300, -50, 50] }]]);
});

test("a map lies on the continent as the formula in world.db says", () => {
  // Wajjun Bazaar: x = 2560 + (0 + 21504) / 96 = 2784, y = 1152 + 1 + (27648 - 0) / 96 = 1441
  const area = areaOf(157167, [], { left: 2560, top: 1152, west: -21504, south: -24576, east: 21504, north: 27648 });
  const middle = onContinent(2784, 1441);
  expect(inMap(area, middle)).toEqual({ x: 0, y: 0 });
  expect(isIn(area, onContinent(2561, 1441))).toBe(true);
  expect(isIn(area, onContinent(2559, 1441))).toBe(false);
});
