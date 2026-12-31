import { expect, test } from "vitest";
import { Flight, between, readingTime, sampled, withoutDetours, type Options, type Stop } from "../src/flight/flight";
import type { Point } from "../src/route-planner/way";

const flat = (line: readonly Point[]) => line.map(() => 0);
const OPTIONS: Options = { speed: 1_000, reach: 900, detour: 3_000 };
const flight = (lines: Point[][], stops: Stop[] = []) => new Flight(lines, stops, flat, OPTIONS);
const stop = (at: Point, more: Partial<Stop> = {}): Stop => ({ is: "task", title: "Here", at, ...more });

test("a way into a dead end and back is left out, but not a long one", () => {
  // 1,000 to the north and back on the way to the east
  const line: Point[] = [[0, 0], [2_000, 0], [2_000, 1_000], [2_000, 0], [4_000, 0]];
  const flown = withoutDetours(sampled(line), 3_000);
  expect(Math.max(...flown.map(([, y]) => y))).toBeLessThan(250);
  expect(flown.at(-1)).toEqual([4_000, 0]);
  expect(Math.max(...withoutDetours(sampled(line), 1_500).map(([, y]) => y))).toBe(1_000);
});

test("into a dead end the way goes until one sees what is in it", () => {
  const line: Point[] = [[0, 0], [2_000, 0], [2_000, 3_000], [2_000, 0], [4_000, 0]];
  const north = (seen: Point[]) => Math.max(...withoutDetours(sampled(line), 9_000, seen).map(([, y]) => y));
  expect(north([])).toBeLessThan(250);
  expect(north([[2_000, 3_000]])).toBeGreaterThan(2_200);
  // This one is seen from the way
  expect(north([[2_000, 600]])).toBeLessThan(250);
});

test("a corner is no detour", () => {
  const line: Point[] = [[0, 0], [2_000, 0], [2_000, 2_000]];
  expect(withoutDetours(sampled(line), 9_000)).toEqual(sampled(line));
});

test("the camera goes from the start to the end and looks where the way goes", () => {
  const it = flight([[[0, 0], [10_000, 0]]]);
  expect(it.placeAt(0)).toEqual([0, 0]);
  expect(it.placeAt(it.end)).toEqual([10_000, 0]);
  // To the east is a quarter turn to the right of the north
  expect(it.at(it.end / 2).turn).toBeCloseTo(Math.PI / 2);
  // 10,000 units with 1,000 in a second, and standing at both ends
  expect(it.end).toBeGreaterThan(10_000);
  expect(it.end).toBeLessThan(17_000);
});

test("the camera never leaps on a way without a jump", () => {
  const it = flight([[[0, 0], [4_000, 0], [4_000, 4_000], [500, 4_000], [500, 8_000]]], [stop([4_000, 200], { look: [5_500, 300] }), stop([500, 4_100])]);
  for (let now = 20; now <= it.end; now += 20) {
    const [a, b] = [it.at(now - 20), it.at(now)];
    // It may turn to something beside the way a bit faster than it flies
    expect(Math.hypot(a.at[0] - b.at[0], a.at[1] - b.at[1])).toBeLessThan(80);
    expect(Math.abs(between(a.turn, b.turn))).toBeLessThan(0.04);
  }
});

test("where the game takes the player to another place, the camera is there at once and is never between them", () => {
  // Also with a stop on each side of it
  const it = flight([[[0, 0], [3_000, 0]], [[50_000, 0], [53_000, 0]]], [stop([3_000, 0], { title: "Leaves" }), stop([50_000, 0], { title: "Arrives" })]);
  for (let now = 0; now <= it.end; now += 20) {
    const [x] = it.at(now).at;
    expect(x < 3_600 || x > 49_400).toBe(true);
  }
  expect(it.halts.map((halt) => it.at(halt.from + 100).at[0] > 40_000)).toEqual([false, true]);
});

test("a stop is long enough to read its words, and the camera looks at what they are about", () => {
  const boss = stop([5_000, 0], { is: "boss", title: "Shiro Tagachi", text: "Interrupt him when he has little health left.", look: [5_000, 900] });
  const it = flight([[[0, 0], [10_000, 0]]], [boss]);
  const [halt] = it.halts;
  expect(halt!.to - halt!.from).toBe(readingTime(boss));
  expect(readingTime(boss)).toBeGreaterThan(3_000);
  const seen = it.at((halt!.from + halt!.to) / 2);
  expect(seen.at.slice(0, 2)).toEqual([5_000, 900]);
  // It stands north of the way to the east, and the camera turns towards it
  expect(seen.turn).toBeGreaterThan(0);
  expect(seen.turn).toBeLessThan(1.2);
  expect(it.told(halt!.from + 100)?.title).toBe("Shiro Tagachi");
  expect(it.told(halt!.from - 3_000)).toBeNull();
  expect(it.told(halt!.to + 3_000)).toBeNull();
});

test("a stop that the way passes twice belongs to the first time, and the next one comes after it", () => {
  // To the east, 200 further north, and back to the west
  const it = flight([[[0, 0], [9_000, 0], [9_000, 600], [0, 600]]], [stop([3_000, 300]), stop([6_000, 0]), stop([3_000, 600])]);
  expect(it.halts.map(({ along }) => Math.round(along / 1_000))).toEqual([3, 6, 16]);
});

test("a door is closed until the camera has come to it, and also after going back", () => {
  const it = flight([[[0, 0], [10_000, 0]]], [stop([4_000, 0], { is: "door", opens: [7] }), stop([8_000, 0], { is: "door", closes: [7, 9] })]);
  const [first, second] = it.halts;
  const closed = (now: number) => it.doors(now).filter((door) => door.isClosed).map((door) => door.plane);
  expect(closed(0)).toEqual([7]);
  expect(closed(first!.to)).toEqual([]);
  expect(closed(second!.to)).toEqual([7, 9]);
  expect(closed(first!.from - 500)).toEqual([7]);
});

test("a brief one is told while the camera flies on", () => {
  const it = flight([[[0, 0], [10_000, 0]]], [stop([5_000, 0], { isBrief: true })]);
  const [halt] = it.halts;
  expect(it.end).toBe(flight([[[0, 0], [10_000, 0]]]).end);
  expect(it.placeAt(halt!.from)[0]).toBeCloseTo(5_000, -2);
  expect(it.told(halt!.from)?.title).toBe("Here");
  expect(it.next(0, 1)).toBeNull();
});

test("going back from the middle of a stop leads to its beginning, and from its beginning to the one before", () => {
  const it = flight([[[0, 0], [10_000, 0]]], [stop([3_000, 0], { title: "A" }), stop([7_000, 0], { title: "B", text: "Long enough to be read for a while" })]);
  const [a, b] = it.halts;
  expect(it.next(0, 1)).toBe(a);
  expect(it.next(a!.from, 1)).toBe(b);
  expect(it.next(b!.from + 2_000, -1)).toBe(b);
  expect(it.next(b!.from, -1)).toBe(a);
  expect(it.next(b!.from, 1)).toBeNull();
});

test("a map without a way does not break it", () => {
  const it = flight([]);
  expect(it.at(500).at).toEqual([0, 0, 0]);
  expect(it.told(500)).toBeNull();
});
