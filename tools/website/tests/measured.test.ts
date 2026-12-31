import { expect, test } from "vitest";
import type { Death } from "../src/build-editor/runs";
import { smaller, knownTeam } from "../src/measured/known";
import { rankOf } from "../src/measured/ranks";
import { groupOf, sumOfFoes, sumOfMap, sumOfMission, thinned, type Kept, type PlayedTeam } from "../src/measured/sums";
import type { Group } from "../src/site/data";
import { player, team } from "./facts";

const died = (by: string, hits: [by: string, skill: number, points: number][] = [[by, 0, 100]]) => ({ by, hits: hits.map(([by, skill, points]) => ({ by, skill, points })) }) as unknown as Death;
const fight = (at: [number, number], deaths: Death[]): Kept["fights"][number] => ({ from: 0, to: 1, at, taken: 0, deaths });
const run = (more: Partial<Kept> = {}): Kept => ({
  seed: 1,
  error: null,
  seconds: 100,
  killed: 10,
  left: 0,
  wipes: 0,
  members: Array.from({ length: 4 }, () => ({ deaths: 0, damage: 0, healing: 0 })),
  fights: [],
  kinds: [],
  way: [[0, 0]],
  ...more,
});
const lost = (more: Partial<Kept> = {}) => run({ error: "the party was wiped", left: 5, wipes: 1, ...more });
const played = (key: string, runs: Kept[]): PlayedTeam => ({ key, name: key, classes: [], runs });
const times = (count: number, it: Kept) => Array.from({ length: count }, () => it);
const group = (number: number, x: number, foes: [string, number, boolean?][]): Group => ({ number, x, y: 0, foes: foes.map(([name, count, boss = false]) => ({ name, count, boss })) });
const nameOf = (skill: number) => `skill ${skill}`;

test("ten good runs count more than one lucky one, and then deaths and time", () => {
  const all = [
    played("lucky", [run({ seconds: 50 })]),
    played("deadly", times(10, run({ members: [{ deaths: 2, damage: 0, healing: 0 }] }))),
    played("slow", times(10, run({ seconds: 300 }))),
    played("quick", times(10, run({ seconds: 200 }))),
    played("bad", [...times(5, run()), ...times(5, lost())]),
  ];
  const { teams, runs } = sumOfMap(1, 8, all, [], nameOf);
  expect(teams.map((it) => it.key)).toEqual(["quick", "slow", "deadly", "lucky", "bad"]);
  expect(runs).toBe(41);
  // Only the runs without a foe left have a time
  expect(teams.at(-1)).toMatchObject({ runs: 10, cleared: 5, seconds: 100, left: 3 });
});

test("a mission is won with foes left, and says why the others have lost it", () => {
  const won = (at: number) => run({ seconds: at + 30, left: 40, mission: { won: at, lost: null } });
  const failed = (at: number, why: string) => run({ seconds: at + 200, left: 40, error: "the party was wiped", mission: { won: null, lost: { at, why } } });
  const place = { map: 1, slug: "square", mode: "hard" as const, party: 8 };
  const stuck = run({ seconds: 900, left: 40, error: "it took too long", mission: { won: null, lost: null } });
  const { teams, lost, runs } = sumOfMission(place, [played("weak", [won(500), failed(100, "Togo died"), failed(300, "Togo died"), stuck]), played("good", [won(400), won(600), won(500), failed(50, "Mhenlo died")])]);
  // The time is that of the end of the mission, and not that of the run
  expect(teams.map(({ key, cleared, seconds, left }) => ({ key, cleared, seconds, left }))).toEqual([{ key: "good", cleared: 3, seconds: 500, left: 0 }, { key: "weak", cleared: 1, seconds: 500, left: 0 }]);
  expect(runs).toBe(8);
  expect(lost).toEqual([["Togo died", 2, 200], ["it took too long", 1, 900], ["Mhenlo died", 1, 50]]);
});

test("a death belongs to the nearest group with the foe that killed", () => {
  const groups = [group(1, 0, [["Wolf", 3]]), group(2, 100, [["Bear", 1], ["Wolf", 1]]), group(3, 500, [["Bear", 1]])];
  expect(groupOf(groups, [10, 0], ["Bear"])?.number).toBe(2);
  expect(groupOf(groups, [10, 0], ["Wolf"])?.number).toBe(1);
  expect(groupOf(groups, [10, 0], [null])).toBeNull();
});

test("the group with the most deaths is the first danger, with what it hit the party with", () => {
  const groups = [group(1, 0, [["Wolf", 2.6]]), group(2, 1_000, [["Bear", 1.2], ["Boss", 1, true]])];
  const teams = [
    played("a", [lost({ fights: [fight([990, 0], [died("Bear", [["Bear", 7, 30], ["Bear", 0, 10]]), died("Boss", [["Boss", 7, 60]]), died("Bear", [])]), fight([5, 0], [died("Wolf")])] })]),
  ];
  const { dangers } = sumOfMap(1, 8, teams, groups, nameOf);
  expect(dangers.map((it) => [it.group, it.deaths])).toEqual([[2, 3], [1, 1]]);
  // Three of four are a lost fight. The 100 points were 90 by the skill, and 10 without one
  expect(dangers[0]).toMatchObject({ boss: "Boss", wipes: 1, foes: [["Bear", 1], ["Boss", 1]], by: [["Bear", 0.667], ["Boss", 0.333]], skills: [["skill 7", 0.9], ["", 0.1]] });
  expect(dangers[1]).toMatchObject({ wipes: 0, foes: [["Wolf", 3]] });
});

test("only a map where everybody stays alive and foes are left is recorded in part", () => {
  const stuck = run({ error: "foes are still left", left: 20 });
  expect(sumOfMap(1, 8, [played("a", [stuck, stuck, lost()])], [], nameOf).isPart).toBe(true);
  expect(sumOfMap(1, 8, [played("a", [lost(), lost(), stuck])], [], nameOf).isPart).toBeUndefined();
  expect(sumOfMap(1, 8, [played("a", [stuck, stuck, run()])], [], nameOf).isPart).toBeUndefined();
});

test("a team that nobody kills still gets to know which groups hurt it the most", () => {
  const groups = [group(1, 0, [["Wolf", 3]]), group(2, 1_000, [["Bear", 2]]), group(3, 2_000, [["Crab", 1]])];
  const at = (x: number, name: string, taken: number, deaths: Death[] = []) => ({ ...fight([x, 0], deaths), taken, killed: { [name]: 1 } });
  const kinds: Kept["kinds"] = [
    { name: "Wolf", to_party: 80, kills: 0, skills: { 0: 60, 7: 20 } },
    { name: "Bear", to_party: 900, kills: 0, skills: { 8: 900 } },
  ];
  const runs = [run({ fights: [at(0, "Wolf", 100), at(1_000, "Bear", 700)], kinds }), run({ fights: [at(0, "Wolf", 60), at(1_000, "Bear", 200), at(2_000, "Crab", 0)], kinds })];
  const { dangers } = sumOfMap(1, 8, [played("a", runs)], groups, nameOf);
  // (700 + 200) / 2 and (100 + 60) / 2, and the crab has done nothing
  expect(dangers.map((it) => [it.group, it.deaths, it.harm])).toEqual([[2, 0, 450], [1, 0, 80]]);
  expect(dangers[1]).toMatchObject({ by: [["Wolf", 1]], skills: [["", 0.75], ["skill 7", 0.25]] });
  // One death counts more than any harm
  const [first] = sumOfMap(1, 8, [played("a", [...runs, run({ fights: [at(0, "Wolf", 10, [died("Wolf")])] })])], groups, nameOf).dangers;
  expect(first).toMatchObject({ group: 1, deaths: 1 });
});

test("the way keeps its corners", () => {
  expect(thinned([[0, 0], [500, 10], [1_000, 0], [1_000, 900], [1_010, 1_000]])).toEqual([[0, 0], [1_000, 0], [1_010, 1_000]]);
  // Back to where it began
  expect(thinned([[0, 0], [1_000, 0], [0, 0]])).toEqual([[0, 0], [1_000, 0], [0, 0]]);
});

test("the rank of a foe is the one on its worst map", () => {
  const foes = sumOfFoes(
    [
      { slug: "bay", teams: [played("a", [run({ fights: [fight([0, 0], [died("Bear"), died("Bear"), died("Wolf"), died("Wolf"), died("Wolf"), died("Crab")])] })])] },
      { slug: "hill", teams: [played("a", [run({ fights: [fight([0, 0], [died("Bear")])] })])] },
    ],
    nameOf,
  );
  expect(foes.Bear).toEqual({ deaths: 3, maps: [["bay", 2], ["hill", 1]], skills: [["", 1]] });
  expect(rankOf(foes, "Bear", 5)).toEqual({ map: "bay", deaths: 2, before: 1, worst: [["Wolf", 3], ["Bear", 2], ["Crab", 1]] });
  // It is always one of those that are shown
  expect(rankOf(foes, "Crab", 2)?.worst).toEqual([["Wolf", 3], ["Crab", 1]]);
  expect(rankOf(foes, "Yeti", 5)).toBeNull();
});

test("a smaller party keeps the player, the best healer and the ones with the most damage", () => {
  const members = ["You", "Gwen", "Ogden", "Norgu", "Livia"].map((name) => player("mesmer", { name }));
  const candidate = { key: "all", team: team(members) };
  const worth = [[0, 0], [50, 10], [5, 300], [90, 0], [20, 20]].map(([damage, healing]) => ({ damage: damage!, healing: healing! }));
  const small = smaller(candidate, 4, worth);
  expect(small.team.members.map((it) => it.name)).toEqual(["You", "Gwen", "Ogden", "Norgu"]);
  // The link to the build editor holds what is needed for the same team
  expect(knownTeam([candidate], small.from!.key, small.from!.members)).toEqual(small.team);
  expect(knownTeam([candidate], "all", null)).toBe(candidate.team);
  expect(knownTeam([candidate], "all", [0, 9])).toBeNull();
  expect(knownTeam([candidate], "gone", null)).toBeNull();
  expect(smaller(candidate, 8, []).from).toBeUndefined();
});
