import { beforeAll, beforeEach, expect, test } from "vitest";
import { check, checksIn } from "../server/checks";
import { knownFor } from "../server/known";
import { boardOf, collect, foundIn, idOfTeam, sums, teamIn, testedTeam, tidy } from "../server/leaderboard";
import { missingOn, measuredFor, overallOf, standings, wantedIn } from "../server/overall";
import { openOwn, type Store } from "../server/store/open";
import { tested } from "../server/store/tables";
import type { Team } from "../src/build-editor/team";
import type { Outcome, Place } from "../src/leaderboard/leaderboard";
import { bare, isBare, isForAll, pointsOn, ranked, sizeOf, sizeOfPlace, type Overall, type Size } from "../src/leaderboard/overall";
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

test("the same heroes are the same team once the player brings nothing", () => {
  const [one, other] = [bare(four(1)), bare(four(1, player("paragon", { secondary: "warrior", headgear: "of the Lightbringer" })))];
  expect(idOfTeam(one)).toBe(idOfTeam(other));
  expect(idOfTeam(bare(four(2)))).not.toBe(idOfTeam(one));
  expect(isBare(one)).toBe(true);
  expect(isBare(four(1))).toBe(false);
  // Neither the map nor a way through the database changes that
  const read = teamIn(game, WAJJUN, JSON.parse(JSON.stringify(one)))!;
  expect([idOfTeam(read), isBare(read)]).toEqual([idOfTeam(one), true]);
});

const good: Outcome = { isCleared: true, seconds: 1_500, deaths: 0, left: 0 };
const send = (own: Team, place: Place, count = 5, outcome = good, version = "v1") =>
  collect(store, game, version, "bob", { version, ...place, teams: [{ team: own, runs: Array.from({ length: count }, (_, at) => ({ seed: 1 + at, ...outcome })) }] });
/** The maps for four, on which nothing but the runs of visitors counts in normal mode. */
const forFour = () => game.facts.maps.filter((it) => isForAll(it) && it.modes.normal && sizeOfPlace(it) === 4).map((it): Place => ({ map: it.id, farm: null, mode: "normal" }));
const listed = async (which: Overall, version = "v1") => {
  const all = await standings(await sums(store), known, version);
  return overallOf(store, known, all, which);
};
const NORMAL: Overall = { size: 4, isBare: false, mode: "normal" };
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
  for (const [size, isBare] of [8, 6, 4].flatMap((size) => [[size, false], [size, true]] as [Size, boolean][])) {
    const { maps, ranked } = await overallOf(null, known, all, { size, isBare, mode: "hard" });
    expect(ranked.length).toBeGreaterThan(5);
    expect(ranked.every((it) => sizeOf(it) === size && it.name !== null && teams.get(it.id)!.isBare === isBare)).toBe(true);
    expect(ranked.map((it) => it.points)).toEqual(ranked.map((it) => it.points).sort((a, b) => b - a));
    expect(maps.map((id) => sizeOfPlace(game.facts.maps.find((it) => it.id === id && !it.farm)!))).toEqual(maps.map(() => size));
    expect(await overallOf(null, known, all, { size, isBare, mode: "normal" })).toEqual({ maps: [], ranked: [] });
  }
});

test("what visitors simulate counts once the server has played it again, and heroes alone have their own list", async () => {
  const places = forFour();
  expect(places.length).toBeGreaterThan(2);
  for (const place of places) for (const number of [1, 2, 3]) for (const own of [four(number), bare(four(number))]) await send(own, place, 5, { ...good, seconds: 1_500 });
  expect((await listed(NORMAL)).ranked).toEqual([]);
  await checkAll();
  const { maps, ranked } = await listed(NORMAL);
  expect(maps).toHaveLength(places.length);
  expect(new Set(ranked.map((it) => it.id))).toEqual(new Set([1, 2, 3].map((it) => idOfTeam(four(it)))));
  expect(ranked[0]).toMatchObject({ points: 100, result: { runs: 5 * places.length, cleared: 5 * places.length } });
  const alone = await listed({ ...NORMAL, isBare: true });
  expect(new Set(alone.ranked.map((it) => it.id))).toEqual(new Set([1, 2, 3].map((it) => idOfTeam(bare(four(it))))));
  // Nobody is told to go without skills: only this list has them
  const board = await boardOf(store, "v1", places[0]!, new Map());
  expect([...board.placed, ...board.waiting].map((it) => it.id).sort()).toEqual(ranked.map((it) => it.id).sort());
  const { others } = await foundIn(store, "v1", places[0]!, new Map());
  expect(others.map((it) => isBare(it.team as Team))).toEqual([false, false, false]);
});

test("a team that is good on many maps is asked for on the others, and its heroes alone as well", async () => {
  const [last, ...places] = forFour();
  for (const place of places) for (const number of [1, 2, 3]) await send(four(number), place);
  // One run says too little
  for (const number of [1, 2, 3]) await send(four(number), last!, 1);
  const all = await standings(await sums(store), known, "v1");
  const missing = await missingOn(game, known, all, last!, async (id) => (await testedTeam(store, id)) as Team | null);
  const ids = missing.map((it) => idOfTeam(it));
  for (const number of [1, 2, 3]) expect(ids).toEqual(expect.arrayContaining([idOfTeam(four(number)), idOfTeam(bare(four(number)))]));
  // Where they have played, only their heroes alone are missing
  const there = await missingOn(game, known, all, places[0]!, async (id) => (await testedTeam(store, id)) as Team | null);
  expect(there.map((it) => isBare(it))).toEqual([true, true, true]);
  const mission = game.facts.maps.find((it) => it.isMission)!;
  expect(await missingOn(game, known, all, { map: mission.id, mode: "normal" }, async () => null)).toEqual([]);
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
