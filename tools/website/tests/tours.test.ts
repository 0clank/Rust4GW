import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { findHome } from "../server/home";
import { OURS } from "../server/ours";
import { bossesOn, rowOf, toursOf } from "../server/tours";
import type { RouteStep } from "../src/community/routes";
import { Flight, optionsFor } from "../src/flight/flight";
import { stopsOf } from "../src/flight/steps";
import { TOLD } from "../src/flight/told";
import { goingThrough } from "../src/flight/tour";
import type { Point } from "../src/route-planner/way";
import type { Files, FoeOf, QuestOf } from "../src/site/data";

const step = (name: string, ...points: Point[]): RouteStep => ({ name, parts: [{ do: "fight", points }] });

/** The planes in all steps of a mission that do this. */
function planesOf(value: unknown, what: "open" | "close"): number[] {
  if (typeof value !== "object" || value === null) return [];
  return Object.entries(value).flatMap(([key, it]) => (key === what && typeof it === "number" ? [it] : key === what && Array.isArray(it) ? it : planesOf(it, what)));
}

const flown = Object.entries(TOLD).map(([slug, told]) => {
  const [leg] = OURS.routes.find((it) => it.id === slug)!.legs;
  const lines = leg!.walk!.lines.map((it) => (told.through ? goingThrough(it, told.through) : it));
  const flight = new Flight(lines, told.stops, (line) => line.map(() => 0), optionsFor("tour", lines));
  const file = readFileSync(join(findHome(), "world/missions", `${slug.replaceAll("-", "_")}.json`), "utf8");
  return { slug, told, flight, mission: JSON.parse(file) as { master_below: number; expert_below: number; in_normal_mode?: { master_below: number; expert_below: number }; steps: unknown } };
});

test.each(flown)("the tour of $slug has the doors and the times of the mission as it is simulated", ({ told, mission }) => {
  const [opens, closes] = [told.stops.flatMap((it) => it.opens ?? []), told.stops.flatMap((it) => it.closes ?? [])];
  expect(planesOf(mission.steps, "open")).toEqual(expect.arrayContaining(opens));
  expect(planesOf(mission.steps, "close")).toEqual(expect.arrayContaining(closes));
  const inMinutes = (it: { master_below: number; expert_below: number }) => ({ master: it.master_below / 60, expert: it.expert_below / 60 });
  expect(told.times?.hard ?? told.times?.normal).toEqual(inMinutes(mission));
  if (mission.in_normal_mode) expect(told.times?.normal).toEqual(inMinutes(mission.in_normal_mode));
});

test.each(flown)("the tour of $slug comes to all of its places in their order, and is short", ({ told, flight }) => {
  expect(flight.halts.map((it) => it.title)).toEqual(told.stops.map((it) => it.title));
  for (const halt of flight.halts) {
    const [x, y] = flight.placeAt(halt.from);
    expect(Math.hypot(x - halt.at[0], y - halt.at[1]), halt.title).toBeLessThan(1_600);
  }
  expect(flight.end).toBeGreaterThan(40_000);
  expect(flight.end).toBeLessThan(170_000);
});

test("a way goes through a door that is open by then, and not around it", () => {
  const around: Point[] = [[0, 0], [1_000, 0], [1_000, -9_000], [3_000, -9_000], [3_000, 0], [4_000, 0]];
  expect(goingThrough(around, [[1_000, 0], [2_000, 100], [3_000, 0]])).toEqual([[0, 0], [1_000, 0], [2_000, 100], [3_000, 0], [4_000, 0]]);
});

test("the way to a place is told when it begins, and what is done there once one is there", () => {
  const stops = stopsOf([step("To the lever", [2_000, 0], [4_000, 0]), step("Open the gate", [4_000, 0]), step("", [5_000, 0]), step("Kill Markis", [8_000, 0])], [0, 0], ["Enter the mission with Dehjah"]);
  expect(stops).toEqual([
    { is: "start", at: [0, 0], title: "Enter the mission with Dehjah" },
    { is: "door", at: [0, 0], title: "To the lever", isBrief: true },
    { is: "door", at: [4_000, 0], title: "Open the gate" },
    { is: "boss", at: [8_000, 0], title: "Kill Markis" },
  ]);
});

test("what is done at the same place is one stop, and the same once more is no stop", () => {
  const stops = stopsOf([step("Siegemaster Lormar", [0, 0]), step("The first part", [100, 0]), step("Fire the trebuchet", [3_000, 0]), step("Take a keg", [6_000, 0]), step("Fire the trebuchet", [9_000, 0])], [0, 0]);
  expect(stops.map((it) => [it.title, it.text, it.isBrief])).toEqual([
    ["Siegemaster Lormar", "The first part.", undefined],
    ["Fire the trebuchet", undefined, undefined],
    ["Take a keg", undefined, undefined],
    ["Fire the trebuchet", undefined, true],
  ]);
});

const boss = (name: string, ...about: Partial<FoeOf["about"][number]>[]) => ({ name, profession: "warrior", about: about.map((it) => ({ map: 7, x: 1, y: 2, hardOnly: false, seldom: false, when: [], ...it })) }) as unknown as FoeOf;
const foesOf = (...foes: FoeOf[]) => ({ foes }) as Files["foes"];

test("a boss who can be at several places says so", () => {
  expect(bossesOn(foesOf(boss("Markis", {}), boss("Balasi", { x: 5 }, { x: 6, hardOnly: true }), boss("Elsewhere", { map: 8 })), 7)).toEqual([
    { name: "Markis", at: [1, 2], profession: "warrior" },
    { name: "Balasi", at: [5, 2], profession: "warrior", onlyIf: "at one of several places" },
    { name: "Balasi", at: [6, 2], profession: "warrior", onlyIf: "at one of several places, only in hard mode" },
  ]);
});

test("each mission has only what is known of it, and is there once", () => {
  const part = (slug: string, isMission = true) => ({ slug, name: slug, isMission, steps: [`Do ${slug}`], profession: null, isNative: null, onlyIf: null });
  const quest = (slug: string, place: number | null) => ({ slug, place, source: `wiki/${slug}` }) as QuestOf;
  const chapters = [{ name: "One", parts: [part("played"), part("seen"), part("some-quest", false)] }, { name: "Two", parts: [part("unknown"), part("unknown"), part("zen-daijun")] }];
  const map = (id: number, hasGround: boolean) => ({ id, hasGround, region: "Kryta" });
  const leg = (map: number, town: boolean, lines: Point[][]) => ({ map, town, steps: [step("Kill Markis", [900, 0])], walk: { lines } });
  const route = (slug: string, map: number) => ({ kind: "campaign", quests: [slug], legs: [leg(map, true, [[[5, 5]]]), leg(map, false, [[[0, 0], [900, 0]]])] });
  const tours = toursOf(
    {
      story: { campaigns: [{ slug: "prophecies", name: "Prophecies", chapters }] },
      quests: { places: [{ map: 7 }, { map: 9 }, { map: 8 }], quests: [quest("played", 0), quest("seen", 1), quest("unknown", null), quest("zen-daijun", 2)] } as unknown as Files["quests"],
      maps: { maps: [map(7, true), map(8, true), map(9, true)] } as Files["maps"],
      foes: foesOf(boss("Markis", {}), boss("Tahmu", { map: 9 })),
    },
    [route("played", 7), route("zen-daijun", 8)] as unknown as Parameters<typeof toursOf>[1],
    TOLD,
  );
  expect(tours.map(rowOf)).toEqual([
    { slug: "played", name: "played", campaign: "Prophecies", known: "way", stops: 2, bosses: 1 },
    { slug: "seen", name: "seen", campaign: "Prophecies", known: "land", stops: 0, bosses: 1 },
    { slug: "unknown", name: "unknown", campaign: "Prophecies", known: "nothing", stops: 0, bosses: 0 },
    { slug: "zen-daijun", name: "zen-daijun", campaign: "Prophecies", known: "all", stops: TOLD["zen-daijun"]!.stops.length, bosses: 3 },
  ]);
  const [played] = tours;
  // Only the way of the mission, and not that in its outpost
  expect(played!.legs.map((it) => it.lines)).toEqual([[[[0, 0], [900, 0]]]]);
  expect(played!.legs[0]!.stops[0]).toMatchObject({ is: "start", title: "Kill Markis" });
});
