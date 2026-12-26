import { expect, test } from "vitest";
import type { Piece } from "./ground";
import { placesOf, readOutposts, type Settled } from "./outposts";
import { splitAt } from "./portal";

test("an outpost has the name that the game shows, and the page of the wiki", () => {
  const list = readOutposts("# map kind campaign region page\n214\tmission\tFactions\tShing Jea Island\tMinister Cho's Estate (outpost)\n249\ttown\tFactions\tShing Jea Island\tTsumei Village\n");
  expect([...list.keys()]).toEqual([214, 249]);
  expect(list.get(214)).toEqual({
    kind: "mission", name: "Minister Cho's Estate", campaign: "Factions", region: "Shing Jea Island", page: "Minister Cho's Estate (outpost)",
  });
});

const box = (left: number, right: number, height = 1000): Piece => ({
  plane: 0, top: height, bottom: 0, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right,
});
const at = (x: number) => ({ x, y: 500 });

/** From west to east: an outpost, an exit at 2000, the land, an exit at 8000 and another outpost. */
const row = new Map([[0, box(0, 2000)], [1, box(2000, 8000)], [2, box(8000, 9000)]]);
const exits = [at(2000), at(8000)];
const ground = splitAt(row, [[0, 1], [1, 2]], exits);

/** Where they are, to the nearest 100: the ground is cut at the exits, which moves the middle a little */
const about = (n: number) => Math.round(n / 100) * 100;
const places = (outposts: Settled[]) =>
  Object.fromEntries([...placesOf(outposts, ground, exits)].map(([id, { x, y, isSure }]) => [id, { x: about(x), y: about(y), isSure }]));

const outpost = (id: number, gates: number[], others: number[] = []) => ({ id, gates: gates.map(at), portals: [...gates, ...others].map(at) });

test("an outpost is on the smaller side of its exit, and not in the land", () => {
  expect(places([outpost(1, [2000]), outpost(2, [8000])])).toEqual({
    1: { x: 1000, y: 500, isSure: true },
    2: { x: 8500, y: 500, isSure: true },
  });
});

test("an outpost with several exits is where most of them are", () => {
  // The one between both exits is larger than what is behind them
  expect(places([outpost(1, [2000, 8000])])).toEqual({ 1: { x: 5000, y: 500, isSure: true } });
});

test("two outposts never have the same ground", () => {
  expect(places([outpost(1, [2000]), outpost(2, [2000, 8000]), outpost(3, [2000])])).toEqual({
    1: { x: 1000, y: 500, isSure: true },
    2: { x: 5000, y: 500, isSure: true },
    // Nothing is left for this one, so it stands at its exit
    3: { x: 2000, y: 500, isSure: false },
  });
});

test("without ground of its own an outpost is at those exits that are together", () => {
  expect(places([outpost(1, [20000, 21000, 90000])])).toEqual({ 1: { x: 20500, y: 500, isSure: false } });
});

test("without exits an outpost is in the middle of the ground", () => {
  expect(places([outpost(1, [])])).toEqual({ 1: { x: 4500, y: 500, isSure: false } });
});
