import { expect, test, vi } from "vitest";
import { castOf } from "../src/cinema/cast";
import { Director } from "../src/cinema/director";
import type { Film, Somebody, Stage } from "../src/cinema/film";
import { boxOf, topOf } from "../src/cinema/box";
import { Land } from "../src/cinema/land";
import { isSameRun, linkToFilm, readFilmLink } from "../src/cinema/link";
import { Pictures } from "../src/cinema/picture";
import { playFilm } from "../src/cinema/play";
import { Playback } from "../src/cinema/playback";
import { standingAt } from "../src/cinema/standing";
import { endOfFilm, momentsOf, scenesOf } from "../src/cinema/story";
import { game, hero, player, team } from "./facts";

const somebody = (id: number, more: Partial<Somebody>): Somebody => ({
  id, side: "foe", name: null, model: 0, level: 20, profession: 1, boss: false, by: null, skill: null, way: [[0, 0, 0, 0]], health: [[0, 100]], gone: null, ...more,
});
const NOTHING = { hurt: [], healed: [], used: [], attacks: [], knocked_down: [], died: [], revived: [], awake: [] };
function filmOf(who: Somebody[], { run = {}, details = {}, doors = [] }: { run?: object; details?: object; doors?: Film["film"]["doors"] } = {}): Film {
  const whole = { is: "run", seed: 1, seconds: 100, error: null, mission: null, is_farm: false, killed: 0, left: 0, members: [{}], fights: [], shrines: [], maps: [[0, 1]], details: { ...NOTHING, ...details }, ...run };
  const team = { name: "One", map: 1, farm: null, mode: "hard", members: [{ name: "Ann", profession: "monk", secondary: null, skills: [] }] };
  return { format: 1, name: "Somewhere", team, run: whole, film: { is: "film", seed: 1, who, doors, shots: [] } } as unknown as Film;
}
const ann = somebody(1, { side: "party", way: [[0, 0, 0, 0], [1_000, 0, 300, 0], [5_000, 0, 300, 0], [5_100, 4_000, 300, 0]] });
const castFor = (film: Film) => castOf(film, (id) => `Skill ${id}`);
const spot = () => ({ x: 0, y: 0, plane: 0, speed: 0, heading: 0, walked: 0 });

/** Flat land of 10 by 10 squares, as high as 100, with a gate from (900, -700) to (1100, -700). */
const stage: Stage = {
  map: 1, region: null, west: 0, north: 0, columns: 11,
  terrain: Array.from({ length: 121 }, (_, at) => (at % 11 === 0 ? 100 : 0)),
  pieces: [[0, 0, 0, 1_900, -1_900, 0, 1_900], [7, -680, 900, 1_100, -720, 900, 1_100]],
  links: [[0, 1]],
  boxes: [],
};

const spirits = team([player("ritualist"), hero("Gwen")], { name: "Spirits", map: 215, mode: "hard" });
const lost = { ...filmOf([]).run, seed: 1_000_007, seconds: 190, mission: { won: null, reward: null, lost: { at: 163.4, why: "Master Togo died" }, goals: [], steps: [] } };

test("a link to a film has the team and the run, and says when the simulation plays it differently now", async () => {
  const link = await linkToFilm(game, spirits, lost.seed, lost);
  expect(link).toMatch(/^\/cinema#team=/);
  const wanted = await readFilmLink(game, link.slice(link.indexOf("#")));
  // The run went on until 190 s, but the mission was over before
  expect(wanted).toEqual({ team: spirits, seed: 1_000_007, took: 163, contest: null });
  if (!wanted || wanted === "broken") throw new Error("not read");
  expect(isSameRun(wanted, lost)).toBe(true);
  expect(isSameRun(wanted, { ...lost, mission: { ...lost.mission, lost: { at: 171, why: "Master Togo died" } } })).toBe(false);
  // Of a team that nobody has played yet
  const any = await linkToFilm(game, spirits, 1);
  expect(await readFilmLink(game, any.slice(any.indexOf("#")))).toEqual({ team: spirits, seed: 1, took: null, contest: null });
  // A run of a contest is played with the simulation of that contest, and its chance can be any
  const ofContest = await linkToFilm(game, spirits, 912_345_678, undefined, "tournament/2027-01-04");
  expect(await readFilmLink(game, ofContest.slice(ofContest.indexOf("#")))).toEqual({ team: spirits, seed: 912_345_678, took: null, contest: "tournament/2027-01-04" });
  expect(isSameRun({ ...wanted, took: null }, lost)).toBe(true);
  expect(await Promise.all(["", "#runs=1", "#team=nonsense&chance=3"].map((it) => readFilmLink(game, it)))).toEqual([null, null, "broken"]);
});

test("a film is made of one run, and an earlier simulation that cannot do it is told", async () => {
  const { film } = filmOf([ann]);
  const progress = { is: "progress", seed: 5, seconds: 60, killed: 1, left: 2 };
  let asked: unknown;
  let lines: object[] = [progress, lost, film];
  vi.stubGlobal("fetch", async (_: string, { body }: { body: string }) => {
    asked = JSON.parse(body);
    return new Response(lines.map((it) => JSON.stringify(it)).join("\n"));
  });
  const heard: unknown[] = [];
  const play = () => playFilm(game, spirits, 5, (line) => heard.push(line), new AbortController().signal);
  expect(await play()).toEqual({ format: 1, name: "Vizunah Square", team: spirits, run: lost, film });
  expect(asked).toMatchObject({ map: 215, mode: "hard", runs: 1, seed: 5, film: true });
  expect(heard).toEqual([progress]);
  lines = [lost];
  await expect(play()).rejects.toThrow("did not tell enough");
  lines = [{ is: "failed", error: "No ground" }];
  await expect(play()).rejects.toThrow("No ground");
  vi.unstubAllGlobals();
});

test("somebody walks between two places, stands, and does not glide when a skill takes it away", () => {
  const actor = castFor(filmOf([ann])).everybody[0]!;
  expect(actor.place(500, spot())).toMatchObject({ x: 0, y: 150, speed: 300, walked: 150 });
  // To the north, also after it has stopped
  expect(actor.place(500, spot()).heading).toBeCloseTo(Math.PI / 2);
  expect(actor.place(3_000, spot())).toMatchObject({ x: 0, y: 300, speed: 0 });
  expect(actor.place(3_000, spot()).heading).toBeCloseTo(Math.PI / 2);
  // 4,000 units in a tenth of a second
  expect(actor.place(5_050, spot())).toMatchObject({ x: 0, y: 300, speed: 0 });
  expect(actor.place(9_000, spot())).toMatchObject({ x: 4_000, y: 300, speed: 0 });
});

test("the dead lie since their last breath, also when their health is told again", () => {
  const actor = castFor(filmOf([somebody(4, { health: [[0, 100], [1_000, 0], [2_000, 40], [3_000, 0], [3_500, 0]] })])).everybody[0]!;
  expect([500, 1_200, 2_500, 9_000].map((t) => actor.diedAt(t))).toEqual([null, 1_000, null, 3_000]);
});

test("a skill is seen while it is used, and whom it is for", () => {
  const details = { used: [[1_000, 3_000, 1, 4, 77, 5, "done"], [6_000, 6_000, 1, 1, 78, 5, "done"]] };
  const actor = castFor(filmOf([ann, somebody(4, {})], { details })).of.get(1)!;
  expect([900, 1_000, 2_900, 3_100].map((t) => actor.castingAt(t)?.skill)).toEqual([undefined, 77, 77, undefined]);
  // Shouts take no time, but one can see them
  expect(actor.castingAt(6_100)?.skill).toBe(78);
  expect([500, 2_000, 6_100].map((t) => actor.targetAt(t))).toEqual([null, 4, null]);
});

test("names: of the member, of the skill for spirits, and none for what the mission calls a group", () => {
  const cast = castFor(filmOf([ann, somebody(4, { side: "spirit", skill: 5 }), somebody(5, { side: "summoned", name: "peasants at the first place" }), somebody(6, { side: "minion_of_foe" })]));
  expect(cast.everybody.map(({ name, side, shape }) => [name, side, shape])).toEqual([["Ann", "party", "monk"], ["Skill 5", "ally", "spirit"], [null, "ally", "warrior"], ["Minion", "foe", "minion"]]);
});

test("the story tells of bosses, gates, goals and the end, but not of the gates that are closed from the beginning", () => {
  const boss = somebody(9, { name: "Sword Ancient Kai", boss: true, health: [[0, 100], [40_000, 0]] });
  const guard = somebody(8, { name: "Shiro'ken Ritualist", health: [[0, 100], [41_000, 0]] });
  const film = filmOf([ann, boss, guard], {
    details: { awake: [[20_000, 40_000, 9]] },
    doors: [[0, 7, true], [0, 8, true], [30_000, 7, false], [30_200, 8, false]],
    run: { mission: { won: 60, reward: "Master's reward", lost: null, goals: [{ name: "Defeat Kai", reached: 40 }, { name: "Another", reached: null }], steps: [] } },
  });
  const told = momentsOf(film, castFor(film)).map(({ t, is }) => [t, is]);
  expect(told).toEqual([[20_000, "boss"], [30_000, "door"], [40_000, "boss-died"], [40_000, "goal"], [60_000, "won"]]);
  // A little after the mission is won, although the run went on
  expect(endOfFilm(film)).toBe(64_000);
});

test("fights that follow each other closely are one scene", () => {
  const fights = [[10_000, 20_000], [23_000, 30_000], [60_000, 70_000]].map(([from, to]) => ({ from, to }));
  expect(scenesOf(filmOf([ann], { run: { fights } }))).toEqual([{ from: 7_500, to: 32_000 }, { from: 57_500, to: 72_000 }]);
});

test("the top of a box is where one stands on it, also when it leans", () => {
  const flat = boxOf([100, 0, 50, 200, 100, 20, 0, 0, 0]);
  expect([topOf(flat, 100, 0), topOf(flat, 199, 49), topOf(flat, 201, 0), topOf(flat, 100, 51)]).toEqual([60, 60, null, null]);
  // Turned by 90 degrees its length goes to the north
  const turned = boxOf([0, 0, 50, 200, 100, 20, 90, 0, 0]);
  expect(topOf(turned, 0, 99)).toBeCloseTo(60);
  expect(topOf(turned, 99, 0)).toBeNull();
  // A ramp without thickness, 45 degrees steep: 30 to one side it is 30 lower or higher
  const ramp = boxOf([0, 0, 50, 200, 100, 0.001, 0, 45, 0]);
  expect(Math.abs(topOf(ramp, 30, 0)! - 50)).toBeCloseTo(30, 1);
});

test("a bridge is as high as the box that is nearest to where its ends let expect it", () => {
  const bridge = (boxes: number[]) => new Land({ ...stage, boxes }).heightAt(1_000, -700, 7);
  expect(bridge([])).toBeCloseTo(100);
  // The box ends at 140, and a roof far above does not count
  expect(bridge([1_000, -700, 130, 400, 400, 20, 0, 0, 0, 1_000, -700, 900, 400, 400, 20, 0, 0, 0])).toBeCloseTo(140);
  // On the land itself boxes do not count
  expect(new Land({ ...stage, boxes: [300, -300, 130, 400, 400, 20, 0, 0, 0] }).heightAt(300, -300, 0)).toBe(100);
});

test("a gate stands across the way, sinks when it opens, and is there again after a jump back", () => {
  const film = filmOf([ann], { doors: [[0, 7, true], [30_000, 7, false]] });
  const land = new Land(stage);
  expect(land.gate(7)).toMatchObject({ at: [1_000, -700, expect.closeTo(100)], length: 200 });
  expect(land.gate(99)).toBeNull();
  const pictures = new Pictures(film, castFor(film), [{ from: 0, land }], { professionOf: () => null, isSpell: () => true }, 60_000);
  const heightAt = (now: number) => pictures.at(now, [0, 0, 0], 1_000).gates[2];
  const closed = heightAt(29_000)!;
  expect(heightAt(30_600)).toBeLessThan(closed);
  // Then nothing of it is drawn any more
  expect(heightAt(40_000)).toBeUndefined();
  expect(heightAt(1_000)).toBe(closed);
});

test("the camera goes to a boss when it comes, but never while a member dies", () => {
  const boss = somebody(9, { name: "Kai", boss: true, way: [[0, 1_500, -1_500, 0]] });
  const at = (died: [number, number][]) => {
    const film = filmOf([somebody(1, { side: "party", way: [[0, 200, -200, 0]] }), boss], { details: { awake: [[20_000, 40_000, 9]], died } });
    const cast = castFor(film);
    const director = new Director(film, cast, [{ from: 0, land: new Land(stage) }], scenesOf(film), momentsOf(film, cast), () => null, 60_000);
    return [10_000, 21_000, 30_000].map((now) => Math.round(director.at(now).at[0]));
  };
  expect(at([])).toEqual([200, 1_500, 200]);
  expect(at([[21_000, 1]])).toEqual([200, 200, 200]);
});

test("a film goes on until its end, and hurries only where nothing happens", () => {
  const film = new Playback(10_000, (now, isHurrying) => (isHurrying && now < 5_000 ? 6 : 1));
  expect(film.step(100)).toBe(false);
  film.toggle();
  for (let i = 0; i < 20; i++) film.step(50);
  const hurried = film.now;
  expect(hurried).toBeGreaterThan(3_000);
  film.go(6_000);
  film.step(50);
  expect(film.now).toBe(6_050);
  // A page that was away for a minute has not missed anything
  film.step(60_000);
  expect(film.now).toBe(6_150);
  film.go(9_990);
  film.step(50);
  expect([film.now, film.plays]).toEqual([10_000, false]);
  // And then from the beginning
  film.toggle();
  expect([film.now, film.plays]).toEqual([0, true]);
});

test("two teams that play against each other are compared by foes and deaths at the same moment", () => {
  const foe = (died: number | null, aside = false) => ({ kind: 0, way: [], died, by: null, ...(aside ? { aside } : {}) });
  const own = { members: [{}, {}], killed: 2, left: 2, foes: [foe(10_000), foe(20_000), foe(null), foe(null), foe(15_000, true)] };
  // The member dies twice. Number 3 is a minion
  const details = { died: [[12_000, 2], [12_000, 3], [30_000, 2]] as [number, number][] };
  const { run } = filmOf([ann], { run: own, details });
  expect(standingAt(run, 9_999)).toEqual({ killed: 0, of: 4, deaths: 0 });
  expect(standingAt(run, 15_000)).toEqual({ killed: 1, of: 4, deaths: 1 });
  expect(standingAt(run, 60_000)).toEqual({ killed: 2, of: 4, deaths: 2 });
  // Nobody has to kill all foes of a mission
  expect(standingAt({ ...run, mission: lost.mission }, 60_000)).toMatchObject({ killed: 2, of: null });
});
