import { expect, test } from "vitest";
import { BOX, type Stage } from "../src/cinema/film";
import { Land } from "../src/cinema/land";
import type { FoeOf, MapOf, NpcOf } from "../src/site/data";
import { Feet, type Spot } from "../src/walk/feet";
import { exitsOf, peopleOn } from "../src/walk/people";

const SIDE = 20;
type Pieces = Stage["pieces"];
const landOf = (pieces: Pieces, links: Stage["links"], boxes: readonly Record<string, number>[] = []) =>
  new Land({ region: null, west: 0, north: 1_824, columns: SIDE, terrain: Array.from({ length: SIDE * SIDE }, () => 0), pieces, links, boxes: boxes.flatMap((box) => BOX.map((it) => box[it] ?? 0)) } as unknown as Stage);

/** Two rooms beside each other, 400 wide and 800 high, with a wall 100 thick between them and a way around it in the north. */
const ROOMS: Pieces = [
  [0, 800, 0, 400, 0, 0, 400],
  [0, 800, 500, 900, 0, 500, 900],
  [0, 1_000, 0, 900, 800, 0, 900],
];
const AROUND: Stage["links"] = [[0, 2], [1, 2]];

const at = ({ x, y }: Spot) => [Math.round(x), Math.round(y)];

test("nobody walks through a wall, but along it", () => {
  const feet = new Feet(landOf(ROOMS, AROUND));
  let spot = feet.nearest(300, 100)!;
  for (let step = 0; step < 200; step++) spot = feet.step(spot, 5, 0);
  expect(spot.x).toBeLessThan(410);
  expect(Math.abs(spot.y - 100)).toBeLessThan(10);
  // Half towards the wall and half beside it
  for (let step = 0; step < 100; step++) spot = feet.step(spot, 3, 3);
  expect(spot.x).toBeLessThan(410);
  expect(spot.y).toBeGreaterThan(250);
});

test("a step over a thin wall is no step, however long it is", () => {
  const feet = new Feet(landOf([[0, 800, 0, 400, 0, 0, 400], [0, 800, 420, 900, 0, 420, 900]], []));
  expect(feet.step(feet.nearest(380, 400)!, 400, 0).x).toBeLessThan(410);
});

test("a click behind a wall leads around it", () => {
  const feet = new Feet(landOf(ROOMS, AROUND));
  const from = feet.nearest(300, 100)!;
  const way = feet.wayTo(from, feet.nearest(600, 100)!)!;
  expect(at(way.at(-1)!)).toEqual([600, 100]);
  expect(Math.max(...way.map((it) => it.y))).toBeGreaterThan(799);
  // Whoever goes from point to point arrives
  let spot = from;
  for (const to of way) for (let step = 0; step < 400 && Math.hypot(to.x - spot.x, to.y - spot.y) > 3; step++) {
    const far = Math.hypot(to.x - spot.x, to.y - spot.y);
    spot = feet.step(spot, ((to.x - spot.x) / far) * 3, ((to.y - spot.y) / far) * 3);
  }
  expect(Math.hypot(spot.x - 600, spot.y - 100)).toBeLessThan(4);
  expect(new Feet(landOf(ROOMS, [])).wayTo(from, feet.nearest(600, 100)!)).toBeNull();
});

test("one goes over a bridge or below it, as one came", () => {
  // From the west to the east on plane 1, whose top is a box 200 high, and from the south to the north under it
  const pieces: Pieces = [[0, 600, 0, 300, 300, 0, 300], [1, 600, 300, 900, 300, 300, 900], [0, 600, 900, 1_200, 300, 900, 1_200], [0, 900, 400, 800, 0, 400, 800]];
  const feet = new Feet(landOf(pieces, [[0, 1], [1, 2]], [{ x: 600, y: 450, z: 100, length: 600, width: 300, height: 200 }]));
  const walk = (from: Spot, east: number, north: number, steps: number) => {
    let spot = from;
    for (let step = 0; step < steps; step++) spot = feet.step(spot, east, north);
    return spot;
  };
  const over = walk(feet.nearest(100, 450)!, 5, 0, 100);
  expect([feet.planeOf(over), Math.round(over.z)]).toEqual([1, 200]);
  expect(feet.planeOf(walk(over, 5, 0, 100))).toBe(0);
  const below = walk(feet.nearest(600, 50)!, 0, 5, 80);
  expect([feet.planeOf(below), below.y, below.z]).toEqual([0, 450, 0]);
});

test("the ground behind an exit belongs to the next map", () => {
  // Two halls with a gate between them, and the map is the western one
  const land = landOf([[0, 1_400, 0, 800, 200, 0, 800], [0, 900, 800, 1_000, 700, 800, 1_000], [0, 1_400, 1_000, 1_800, 200, 1_000, 1_800]], [[0, 1], [1, 2]]);
  const free = new Feet(land);
  expect(free.wayTo(free.nearest(100, 800)!, free.nearest(1_700, 800)!)).not.toBeNull();
  const feet = new Feet(land, (x) => x < 900);
  let spot = feet.nearest(700, 800)!;
  for (let step = 0; step < 200; step++) spot = feet.step(spot, 5, 0);
  expect(spot.x).toBeGreaterThan(880);
  expect(spot.x).toBeLessThan(900);
  expect(feet.wayTo(spot, free.nearest(1_700, 800)!)).toBeNull();
});

test("the camera is stopped by a wall, but not by the arch in which somebody stands", () => {
  const land = landOf(ROOMS, AROUND, [{ x: 450, y: 400, z: 100, length: 100, width: 800, height: 200 }]);
  expect(land.freeUntil([300, 400, 100], [700, 400, 100])).toBeCloseTo(0.25);
  expect(land.freeUntil([300, 400, 100], [700, 400, 700])).toBe(1);
  expect(land.freeUntil([450, 400, 100], [800, 400, 100])).toBe(1);
});

test("foes of the mode stand on a map, or those of the other one if nobody recorded any", () => {
  const foe = (name: string, spots: FoeOf["spots"]) => ({ slug: name, name, profession: "monk", boss: false, spots }) as unknown as FoeOf;
  const foes = [foe("both", [[1, 0, 5, 10, 10], [1, 1, 25, 20, 20]]), foe("normal", [[2, 0, 7, 0, 0]])];
  const npc = { slug: "guard", name: "Guard", kind: "guard", profession: null, spots: [[1, 0, 0], [1, 50, 0], [1, 900, 0], [2, 0, 0]] } as unknown as NpcOf;
  const names = (map: number, mode: "hard" | "normal") => peopleOn(map, foes, [npc], mode).map((it) => `${it.name}, ${it.words}, ${it.x}`);
  expect(names(1, "hard")).toEqual(["both, Level 25, monk, 20", "Guard, Guard, 0", "Guard, Guard, 900"]);
  expect(names(2, "hard")).toEqual(["normal, Level 7, monk, 0", "Guard, Guard, 0"]);
});

test("exits lead only to maps whose ground is known", () => {
  // connections.txt: Wajjun Bazaar leads to Nahpui Quarter, the Undercity, Xaquang Skyway and The Marketplace
  const map = (id: number, hasGround: boolean) => [id, { id, name: `Map ${id}`, what: null, hasGround } as unknown as MapOf] as const;
  expect(exitsOf(239, new Map([map(31, true), map(216, false)])).map((it) => it.name)).toEqual(["Map 31"]);
});
