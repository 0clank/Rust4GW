import { expect, test } from "vitest";
import { amountOf, Heat, heatOf, packed, peaksOf, REACH, shareOf, type Spot } from "../src/heat/heat";
import { colorOf } from "../src/heat/paint";
import { fromWhere, fromYours, inRuns, shortOf, whyNot, wordsOf } from "../src/heat/words";
import { recordedOf } from "../src/map-viewer/heat";
import type { RecordedSpot } from "../src/map-viewer/world";

type Told = Parameters<typeof heatOf>[0][number];
type Fight = Told["fights"][number];

/** One place for each second. */
const WAY: [number, number][] = [[0, 0], [100, 100], [300, 0], [-1, -1]];
const fight = (from: number, to: number, deaths: { t: number; at?: [number, number] }[] = []): Fight => ({
  from,
  to,
  at: [9_000, 9_000],
  taken: 0,
  deaths: deaths.map((it) => ({ member: 0, by: "", skill: 0, hits: [], ...it })),
});
const spot = (x: number, y: number, amount: number, run?: number | string): Spot => ({ x, y, amount, ...(run === undefined ? {} : { run }) });

test("the time of a fight belongs to the squares of 250 in which the player was", () => {
  // Half of the first second, all of the next, and half of the third
  expect(packed([{ way: WAY, fights: [fight(500, 2_500)] }]).fights).toEqual([125, 125, 1.5, 375, 125, 0.5]);
  // West and south of the middle of the map. After the end of the way it is where the fight was
  expect(packed([{ way: WAY, fights: [fight(3_000, 5_000)] }]).fights).toEqual([-125, -125, 1, 9_125, 9_125, 1]);
});

test("fights of several runs at the same place are added, and each run keeps its own deaths", () => {
  const first = { way: WAY, fights: [fight(0, 1_000, [{ t: 500, at: [40, 50] }]), fight(1_000, 2_000, [{ t: 1_500 }])] };
  const { deaths, fights } = heatOf([first, { way: WAY, fights: [fight(0, 1_000)] }, { way: WAY, fights: [] }]);
  expect(fights).toEqual({ runs: 3, spots: [spot(125, 125, 3)] });
  // Runs from before a death had a place take that of the player
  expect(deaths).toEqual({ runs: 3, spots: [spot(40, 50, 1, 0), spot(100, 100, 1, 0)] });
});

test("the heat is for one run, the highest at the place itself, and ends at its reach", () => {
  const heat = new Heat({ runs: 2, spots: [spot(1_000, 2_000, 3)] });
  expect(heat.highest).toBeCloseTo(1.5);
  expect(heat.at(1_000, 2_000)).toBeCloseTo(1.5);
  // (1 - (300 / 900)²)² = 64 / 81
  expect(heat.at(1_300, 2_000)).toBeCloseTo((1.5 * 64) / 81);
  expect(heat.at(1_000 - REACH, 2_000)).toBeCloseTo(0);
  expect(heat.at(90_000, 2_000)).toBe(0);
});

test("its first row is the north, as in a picture", () => {
  const heat = new Heat({ runs: 1, spots: [spot(0, 5_000, 9), spot(0, 0, 1)] });
  const half = heat.values.length / 2;
  expect(Math.max(...heat.values.slice(0, half))).toBeCloseTo(9);
  expect(Math.max(...heat.values.slice(half))).toBeCloseTo(1);
  expect(heat.area.north).toBeGreaterThan(heat.area.south);
  expect(heat.at(0, 5_000)).toBeCloseTo(9);
});

test("the hottest places come first, and what is around one is not another", () => {
  const heat = new Heat({ runs: 1, spots: [spot(0, 0, 2), spot(100, 0, 2), spot(5_000, 0, 9), spot(20_000, 0, 1), spot(40_000, 0, 0.1)] });
  const peaks = peaksOf(heat, 5);
  expect(peaks.map(({ x }) => Math.round(x / 1_000))).toEqual([5, 0, 20]);
  expect(peaksOf(heat, 1)).toHaveLength(1);
  expect(peaksOf(new Heat({ runs: 1, spots: [] }), 5)).toEqual([]);
});

test("one bad run is told apart from a place where many have died", () => {
  const heat = new Heat({ runs: 10, spots: [spot(0, 0, 1, 4), spot(50, 0, 1, 4), spot(9_000, 0, 1, 1), spot(9_050, 0, 1, 2)] });
  expect(heat.at(0, 0)).toBeCloseTo(heat.at(9_000, 0));
  expect([heat.runsAt(0, 0), heat.runsAt(9_000, 0)]).toEqual([1, 2]);
  expect(inRuns(1, 10)).toBe("in 1 of 10 runs");
  // Of fights nobody knows, and with one run it goes without saying
  expect(new Heat({ runs: 10, spots: [spot(0, 0, 1)] }).runsAt(0, 0)).toBeNull();
  expect([inRuns(null, 10), inRuns(1, 1)]).toEqual([null, null]);
});

test("recorded runs count by mode, and for loot only those that tell of it", () => {
  const seen = (stay: string, hard: boolean, what: string, amount: number): RecordedSpot => ({ stay, hard, what, amount, x: 0, y: 0 });
  const { normal, hard } = recordedOf([
    seen("a", true, "fight", 2_500),
    seen("a", true, "death", 1),
    seen("b", true, "fight", 1_000),
    seen("b", true, "coins", 3),
    seen("b", true, "gold", 1),
    seen("c", false, "fight", 4_000),
  ]);
  expect(hard.fights).toEqual({ runs: 2, spots: [spot(0, 0, 2.5, "a"), spot(0, 0, 1, "b")] });
  expect(hard.deaths).toEqual({ runs: 2, spots: [spot(0, 0, 1, "a")] });
  expect(hard.loot).toEqual({ runs: 1, spots: [spot(0, 0, 3, "b"), spot(0, 0, 1, "b")] });
  expect(normal.fights?.runs).toBe(1);
  // Nobody died there, which is not the same as nobody knows
  expect(normal.deaths).toEqual({ runs: 1, spots: [] });
  expect(normal.loot).toBeUndefined();
});

test("the numbers beside the colors are those that have the color", () => {
  expect(amountOf(shareOf(3, 12), 12)).toBeCloseTo(3);
  expect(shareOf(0, 0)).toBe(0);
  // Nothing is not painted at all, and the most covers the ground
  expect(colorOf("deaths", 0)[3]).toBe(0);
  expect(colorOf("deaths", 1)[3]).toBe(1);
});

test("the words tell where the numbers are from", () => {
  const spots = [spot(0, 0, 1)];
  expect(fromWhere("simulated", "hard", "deaths", { runs: 47, spots })).toBe("Simulated: 47 known teams, one run each, hard mode.");
  expect(fromWhere("recorded", "normal", "deaths", { runs: 1, spots: [] })).toBe("Recorded in the game: 1 run, normal mode. Nobody of the party died.");
  expect(fromYours("fights", { runs: 10, spots })).toBe("Simulated: 10 runs of your team.");
  expect(whyNot("recorded", "hard", "loot")).toBe("Nobody has recorded loot here in hard mode yet.");
  expect([wordsOf("deaths", 1), wordsOf("deaths", 0.01), wordsOf("loot", 2.14), wordsOf("fights", 80)]).toEqual(["1 death", "fewer than 0.1 deaths", "2.1 drops", "1:20 of fights"]);
  expect([shortOf("fights", 28), shortOf("deaths", 0.01), shortOf("loot", 0)]).toEqual(["0:28", "<0.1", "0"]);
});
