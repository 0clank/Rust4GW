import { beforeAll, beforeEach, expect, test } from "vitest";
import { check, checksIn } from "../server/checks";
import { knownFor } from "../server/known";
import { boardOf, collect, idOfTeam, placesOf, sums, teamIn, testedTeam, tidy } from "../server/leaderboard";
import { missingOn, measuredFor, oursIn, overallOf, standings, wantedIn } from "../server/overall";
import { openOwn, type Store } from "../server/store/open";
import { run as runs, tested } from "../server/store/tables";
import type { Team } from "../src/build-editor/team";
import type { Outcome, Place, Placed } from "../src/leaderboard/leaderboard";
import { fieldOf, pointsOn, ranked, sizeOf, sizeOfPlace, type Overall } from "../src/leaderboard/overall";
import type { Result } from "../src/measured/results";
import type { Known } from "../src/team-finder/known";
import { game, hero, member, player, run, skill, team } from "./facts";

let store: Store;
let known: Known;
beforeAll(async () => {
  store = await openOwn();
  known = await knownFor(game);
});
beforeEach(async () => void (await store.delete(tested)));

const did = (seconds: number, more: Partial<Result> = {}): Result => ({ runs: 10, cleared: 10, deaths: 0, seconds, left: 0, ...more });
const on = (map: number, results: Record<string, Result>) => ({ map, results: new Map(Object.entries(results)) });

test("the best team of a map has 100 points, and what goes wrong costs time", () => {
  const points = pointsOn(
    new Map([
      ["best", did(1_000)],
      ["slow", did(2_000)],
      // 1,000 seconds and 5 minutes for five deaths
      ["dying", did(1_000, { deaths: 5 })],
      // Half of the runs take 1,000 seconds, and the others as long as is usual here, 1,000 as well, and half an hour more. Two foes left on average are a minute
      ["failing", did(1_000, { cleared: 5, left: 2 })],
    ]),
  )!;
  expect(points.get("best")).toBe(100);
  expect(points.get("slow")).toBe(50);
  expect(points.get("dying")).toBeCloseTo((100 * 1_000) / 1_300);
  expect(points.get("failing")).toBeCloseTo((100 * 1_000) / 1_960);
});

test("one lucky run is not what the others have to reach", () => {
  const points = pointsOn(new Map([["lucky", did(500, { runs: 1, cleared: 1 })], ["good", did(1_000)], ["slow", did(2_000)]]))!;
  expect(Object.fromEntries(points)).toEqual({ lucky: 100, good: 100, slow: 50 });
  // Two teams are too few to say who is good on a map
  expect(pointsOn(new Map([["one", did(500)], ["other", did(1_000)]]))).toBeNull();
});

test("in a mission, what goes wrong costs a part of its usual time, however short it is", () => {
  const of = (usual: number) =>
    Object.fromEntries(
      pointsOn(
        new Map([
          ["best", did(usual)],
          ["dying", did(usual, { deaths: 2 })],
          ["losing", did(usual, { cleared: 5 })],
        ]),
        "missions",
      )!,
    );
  // Two deaths are a tenth of the time. A lost run takes the usual time and one and a half times as much again, so half of them are 1.75 times it
  for (const usual of [100, 1_000]) expect(of(usual)).toEqual({ best: 100, dying: expect.closeTo(100 / 1.1), losing: expect.closeTo(100 / 1.75) });
});

test("a map on which a team has not played counts like its worst one", () => {
  const { maps, scores } = ranked([
    on(1, { all: did(1_000), some: did(1_000), one: did(1_000) }),
    on(2, { all: did(1_250), some: did(2_000), other: did(1_000) }),
    on(3, { all: did(1_000), other: did(1_000), third: did(1_000) }),
    // Nobody can be compared here
    on(4, { all: did(1_000) }),
  ]);
  expect(maps).toEqual([1, 2, 3]);
  // Who has played on one of three maps is on no list
  expect(scores.map((it) => [it.id, Math.round(it.points), it.on.length])).toEqual([
    ["other", 100, 2],
    ["all", 93, 3],
    ["some", 67, 2],
  ]);
  expect(scores[1]!.result).toEqual({ runs: 30, cleared: 30, deaths: 0, seconds: expect.closeTo(3_250 / 3), left: 0 });
});

const WAJJUN: Place = { map: 239, farm: null, mode: "hard" };
const heroes = (number: number) => [hero("Gwen", { skills: [skill("Energy Surge").id, 0, 0, 0, 0, 0, 0, 0], points: { "Domination Magic": number % 12 } }), hero("Norgu"), hero("Razah")];
const spirits = (more = {}) => player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0], ...more });
/** Four people, and other heroes for each number. */
const four = (number: number, own = spirits()): Team => team([own, ...heroes(number)]);

const good: Outcome = { isCleared: true, seconds: 1_500, deaths: 0, left: 0 };
const send = (own: Team, place: Place, count = 5, outcome = good, version = "v1") =>
  collect(store, game, version, "bob", { version, ...place, teams: [{ team: own, runs: Array.from({ length: count }, (_, at) => ({ seed: 1 + at, ...outcome })) }] });
/** The maps for four, on which nothing but the runs of visitors counts in normal mode. */
const forFour = () => game.facts.maps.filter((it) => fieldOf(it) === "maps" && it.modes.normal && sizeOfPlace(it) === 4).map((it): Place => ({ map: it.id, farm: null, mode: "normal" }));
const listed = async (which: Overall, version = "v1") => {
  const all = await standings(await sums(store), known, version);
  return overallOf(store, known, all, which);
};
const NORMAL: Overall = { on: "maps", size: 4, mode: "normal" };
async function checkAll(version = "v1") {
  const wanted = async () => wantedIn(await standings(await sums(store), known, version));
  for (let [one] = await checksIn(store, version, await wanted()); one; [one] = await checksIn(store, version, await wanted())) {
    const { seconds, deaths, isCleared, left } = good;
    await check(store, game, version, one, async (_, seed) => run({ seed, seconds, left, error: isCleared ? null : "wiped", members: [member({ deaths })] }));
  }
}

test("before anybody has simulated, the known teams that we have measured are ranked by size", async () => {
  const { teams } = await measuredFor(known);
  // Whoever simulates one of them adds runs to the same one
  for (const [id, { team }] of teams) expect(idOfTeam(teamIn(game, WAJJUN, team)!), team.name).toBe(id);
  const all = await standings([], known, "v1");
  for (const size of [8, 6, 4] as const) {
    const { maps, ranked } = await overallOf(null, known, all, { on: "maps", size, mode: "hard" });
    expect(ranked.length).toBeGreaterThan(5);
    expect(ranked.every((it) => sizeOf(it) === size && it.name !== null && it.members[0]!.hero === null && it.members[0]!.skills.some((id) => id !== 0))).toBe(true);
    expect(ranked.map((it) => it.points)).toEqual(ranked.map((it) => it.points).sort((a, b) => b - a));
    expect(maps.map((id) => sizeOfPlace(game.facts.maps.find((it) => it.id === id && !it.farm)!))).toEqual(maps.map(() => size));
    expect(await overallOf(null, known, all, { on: "maps", size, mode: "normal" })).toEqual({ maps: [], ranked: [] });
  }
});

test("what visitors simulate counts once the server has played it again", async () => {
  const places = forFour();
  expect(places.length).toBeGreaterThan(2);
  for (const place of places) for (const number of [1, 2, 3]) await send(four(number), place);
  expect((await listed(NORMAL)).ranked).toEqual([]);
  await checkAll();
  const { maps, ranked } = await listed(NORMAL);
  expect(maps).toHaveLength(places.length);
  expect(new Set(ranked.map((it) => it.id))).toEqual(new Set([1, 2, 3].map((it) => idOfTeam(four(it)))));
  expect(ranked[0]).toMatchObject({ points: 100, result: { runs: 5 * places.length, cleared: 5 * places.length } });
});

test("a team that is good on many maps is asked for on the others", async () => {
  const [last, ...places] = forFour();
  for (const place of places) for (const number of [1, 2, 3]) await send(four(number), place);
  // One run says too little
  for (const number of [1, 2, 3]) await send(four(number), last!, 1);
  const all = await standings(await sums(store), known, "v1");
  const missing = await missingOn(game, known, all, last!, async (id) => (await testedTeam(store, id)) as Team | null);
  expect(new Set(missing.map((it) => idOfTeam(it)))).toEqual(new Set([1, 2, 3].map((it) => idOfTeam(four(it)))));
  const there = await missingOn(game, known, all, places[0]!, async (id) => (await testedTeam(store, id)) as Team | null);
  expect(there).toEqual([]);
  // Nobody can clear a map that is only recorded in part, so it is on no list
  const maps = game.facts.maps.map((it) => (it.id === last!.map ? { ...it, onlyPart: "the east" } : it));
  const part: typeof game = Object.assign(Object.create(game), { facts: { ...game.facts, maps } });
  expect(await missingOn(part, known, all, last!, async (id) => (await testedTeam(store, id)) as Team | null)).toEqual([]);
});

const MISSIONS = game.facts.maps.filter((it) => fieldOf(it) === "missions");

test("missions have lists of their own, and do not count among the maps", async () => {
  const all = await standings([], known, "v1");
  const missions = (await overallOf(null, known, all, { on: "missions", size: 8, mode: "hard" })).maps;
  expect(missions.length).toBeGreaterThan(2);
  expect(missions.every((id) => MISSIONS.some((it) => it.id === id))).toBe(true);
  const maps = (await overallOf(null, known, all, { on: "maps", size: 8, mode: "hard" })).maps;
  expect(maps.filter((id) => missions.includes(id))).toEqual([]);
});

test("the leaderboard of a mission begins with our own runs, and those of visitors take their place", async () => {
  const oursAt = await oursIn(known);
  const place: Place = { map: MISSIONS.find((it) => it.name === "Imperial Sanctum")!.id, farm: null, mode: "hard" };
  const board = () => boardOf(store, "v1", place, new Map(), oursAt(place));
  const { placed: before } = await board();
  expect(before.length).toBeGreaterThan(5);
  expect(before.every((it) => it.isOurs && it.result.runs >= 5 && it.name)).toBe(true);
  const row = async () => (await placesOf(store, game, "v1", new Map(), oursAt)).find((it) => it.map === place.map && it.mode === "hard" && !it.farm)!;
  expect(await row()).toMatchObject({ runs: 0, teams: before.length, best: { id: before[0]!.id, isOurs: true } });
  // The same team, played by a visitor: with fewer runs than ours it changes nothing
  const last = before.at(-1)!;
  const own = (await measuredFor(known)).teams.get(last.id)!.team;
  const lineOf = ({ placed }: { placed: Placed[] }) => placed.filter((it) => it.id === last.id);
  await send(own, place, last.result.runs - 1);
  await store.update(runs).set({ isChecked: true });
  expect(lineOf(await board())).toEqual([last]);
  await send(own, place, last.result.runs);
  await store.update(runs).set({ isChecked: true });
  const after = await board();
  expect(lineOf(after)).toMatchObject([{ result: { runs: last.result.runs, seconds: good.seconds }, isEarlier: false }]);
  expect(lineOf(after)[0]!.isOurs).toBeUndefined();
  expect(after.placed).toHaveLength(before.length);
  // On maps, only visitors are on the leaderboard
  expect(oursAt(WAJJUN)).toEqual([]);
});

test("nobody gets onto a list with more people than the game lets in", async () => {
  const [place] = forFour();
  expect(await send(team([spirits(), ...heroes(1), hero("Olias")]), place!)).toBe(0);
  const { teams, on } = await measuredFor(known);
  for (const [name, results] of on) {
    const { party } = game.facts.maps.find((it) => it.id === Number(name.split(" ")[0]) && !it.farm)!;
    for (const id of results.keys()) expect(teams.get(id)!.team.members.length).toBeLessThanOrEqual(party ?? 8);
  }
});

test("the runs of the best teams overall are kept, also where they are not among the best", async () => {
  const [place] = forFour();
  for (let number = 0; number < 101; number++) await send(four(1, spirits({ headgear: `of ${number}` })), place!, 1, { ...good, deaths: number === 7 ? 9 : 0 });
  const id = idOfTeam(four(1, spirits({ headgear: "of 7" })));
  const isThere = async () => (await sums(store)).some((it) => it.teamId === id);
  await tidy(store, "v1", new Set([id]));
  expect(await isThere()).toBe(true);
  await tidy(store, "v1");
  expect(await isThere()).toBe(false);
}, 30_000);
