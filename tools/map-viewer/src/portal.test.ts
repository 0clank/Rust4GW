import { expect, test } from "vitest";
import { planesAt, walls, type Piece } from "./ground";
import { allLinks, splitAt, splitHeights } from "./portal";
import { unreachable } from "./reach";

const piece = (top: number, bottom: number, left: number, right: number): Piece => ({
  plane: 0, top, bottom, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});
const area = (pieces: Iterable<Piece>) =>
  [...pieces].reduce((sum, p) => sum + ((p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft)) / 2, 0);

/** One long piece from west to east, 300 wide in the middle, with a wide place at both ends. */
const hall = new Map([[0, piece(300, 0, 0, 10000)], [1, piece(2000, 300, 0, 3000)], [2, piece(2000, 300, 7000, 10000)]]);
const links: [number, number][] = [[0, 1], [0, 2]];
const exit = { x: 5000, y: 150 };

function red(pieces: Map<number, Piece>, between: [number, number][], exits: { x: number; y: number }[], from: { x: number; y: number }) {
  const ground = splitAt(pieces, between, exits);
  const beyond = unreachable(ground, exits, [from]);
  return (x: number, y: number) => planesAt([...ground.pieces].filter(([place]) => beyond.has(place)).map(([, p]) => p), x, y).length > 0;
}

test("a piece that lies on both sides of a portal is out of reach only behind it", () => {
  const isRed = red(hall, links, [exit], { x: 1000, y: 1000 });
  expect([1000, 4900, 5100, 9000].map((x) => isRed(x, 150))).toEqual([false, false, true, true]);
});

test("a portal in a slanted way is closed across it, not from north to south", () => {
  // Goes up to the right as far as it goes to the side, so its sides are at 45 degrees
  const slant: Piece = { plane: 0, top: 4000, topLeft: 4000, topRight: 4400, bottom: 0, bottomLeft: 0, bottomRight: 400 };
  const isRed = red(new Map([[0, slant]]), [], [{ x: 2200, y: 2000 }], { x: 200, y: 100 });
  // Both are as far north as the portal or as far east, but one is before it and the other behind it
  expect([isRed(2060, 2000), isRed(2340, 2000)]).toEqual([false, true]);
  expect([isRed(2140, 1860), isRed(2260, 2140)]).toEqual([false, true]);
});

test("a post in the portal does not leave a way around it", () => {
  // Between 100 and 200 there is no ground from 4900 to 5100
  const post = new Map([
    [0, piece(300, 200, 0, 10000)], [1, piece(200, 100, 0, 4900)], [2, piece(200, 100, 5100, 10000)], [3, piece(100, 0, 0, 10000)],
  ]);
  const isRed = red(post, [[0, 1], [0, 2], [1, 3], [2, 3]], [{ x: 5000, y: 250 }], { x: 1000, y: 150 });
  for (const y of [50, 250]) expect([isRed(4500, y), isRed(5500, y)]).toEqual([false, true]);
});

test("splitting loses no ground and puts no wall into an open portal", () => {
  const ground = splitAt(hall, links, [exit]);
  expect(area(ground.pieces.values())).toBeCloseTo(area(hall.values()), 3);
  const near = walls(ground.pieces, allLinks(ground)).filter((line) => Math.abs((line.x1 + line.x2) / 2 - 5000) < 200 && Math.abs((line.y1 + line.y2) / 2 - 150) < 100);
  expect(near).toEqual([]);
});

test("an exit that one can walk around makes nothing red", () => {
  // A round way of 2000 to 2000, where the exit is on the west side, made of flat pieces as in the game
  const yard = new Map([[0, piece(2000, 1700, 0, 2000)], [1, piece(300, 0, 0, 2000)]]);
  const ways: [number, number][] = [];
  for (const [side, left] of [[10, 0], [20, 1700]] as const) {
    for (let i = 0; i < 7; i++) {
      yard.set(side + i, piece(1700 - i * 200, 1500 - i * 200, left, left + 300));
      ways.push([i === 0 ? 0 : side + i - 1, side + i]);
    }
    ways.push([side + 6, 1]);
  }
  const isRed = red(yard, ways, [{ x: 150, y: 1000 }], { x: 1000, y: 1850 });
  expect([isRed(150, 1100), isRed(150, 900), isRed(1850, 1000), isRed(1000, 150)]).toEqual([false, false, false, false]);
});

test("very thin pieces, and those without a height, do not lead through a closed portal", () => {
  // As the game has them: a slanted portal through pieces of 6, 3 and 0 units
  const thin = new Map([
    [0, piece(1000, 500, 0, 10000)], [1, piece(500, 494, 0, 10000)], [2, piece(494, 494, 0, 10000)],
    [3, piece(494, 491, 0, 10000)], [4, piece(491, 0, 0, 10000)],
  ]);
  const isRed = red(thin, [[0, 1], [1, 2], [2, 3], [3, 4]], [{ x: 5000, y: 495 }], { x: 1000, y: 200 });
  for (const y of [100, 492, 497, 900]) expect([isRed(4800, y), isRed(5200, y)]).toEqual([false, true]);
});

test("an exit in open ground, where no line closes the way, does not stop the page", () => {
  const field = new Map([[0, piece(20000, 0, 0, 20000)]]);
  const isRed = red(field, [], [{ x: 10000, y: 10000 }], { x: 1000, y: 1000 });
  expect([isRed(1000, 1000), isRed(19000, 19000)]).toEqual([false, false]);
});

test("the parts of a piece have the heights that it had there", () => {
  // Rises by 1 for each unit to the east
  const heights = new Map([[0, { columns: 2, all: [0, 10000, 0, 10000] }]]);
  const ground = splitAt(hall, links, [exit]);
  const split = splitHeights(heights, hall, ground);
  const parts = [...ground.from].filter(([, old]) => old === 0).map(([place]) => ({ ...ground.pieces.get(place)!, ...split.get(place)! }));
  expect(parts.length).toBeGreaterThan(1);
  for (const p of parts) {
    [p.topLeft, p.topRight, p.bottomLeft, p.bottomRight].forEach((x, i) => expect(p.all[i]).toBeCloseTo(x, 3));
  }
});
