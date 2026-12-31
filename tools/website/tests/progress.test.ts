import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { beforeAll, expect, test } from "vitest";
import { preparedFiles } from "../server/prepared";
import { NOTHING, type Result } from "../src/measured/results";
import type { Files } from "../src/site/data";
import { mostOn } from "../src/measured/known";
import { loadTeams } from "../src/measured/measured";
import { loadExperiments } from "../src/build-editor/experiments";
import { loadPresets } from "../src/build-editor/presets";
import { elites, goalsIn, missions, vanquishes, type Goal } from "../src/progress/goals";
import { bestKnown, inOrder, leftToPlay, missingIn, optionOf, playable, resultIn, shelfOf, sized, type About, type Goes, type Option, type Spot } from "../src/progress/next";
import { buildAt } from "../src/team-finder/build";
import { EVERYTHING } from "../src/team-finder/have";
import type { Known } from "../src/team-finder/known";
import { teamsFor, waysToPlay } from "../src/team-finder/teams";
import { slugOf } from "../src/site/data";
import { game, hero, player, skill, team } from "./facts";

let files: Pick<Files, "maps" | "story" | "start">;
let known: Known;
beforeAll(async () => {
  const prepared = preparedFiles(resolve(import.meta.dirname, "../../.."));
  const read = async (name: string) => JSON.parse(gunzipSync((await prepared(`${name}.json`))!.bytes).toString()) as never;
  files = { maps: await read("maps"), story: await read("story"), start: await read("start") };
  known = { game, presets: await loadPresets(), experiments: await loadExperiments(), overview: null, players: null };
}, 120_000);

const perCampaign = (all: ReturnType<typeof vanquishes>) => all.map((it) => [it.name, goalsIn([it]).length]);

// https://wiki.guildwars.com/wiki/Vanquisher has 54, 33 and 34 areas, and 15 of Eye of the North
test("the vanquishes are as many as each title needs, each in one region", () => {
  const all = vanquishes(files.maps.maps);
  expect(perCampaign(all)).toEqual([["Prophecies", 54], ["Factions", 33], ["Nightfall", 34], ["Eye of the North", 15]]);
  expect(all.flatMap((it) => it.titles.hard ?? [])).toEqual(["Tyrian Vanquisher", "Canthan Vanquisher", "Elonian Vanquisher"]);
  expect(all[0]!.parts.find((it) => it.name === "Ascalon")!.goals.map((it) => it.name)).toContain("Ascalon Foothills");
  expect(goalsIn(all).filter((it) => it.map.what === "mission")).toEqual([]);
});

// https://wiki.guildwars.com/wiki/Protector: 25, 13 and 20 missions. The first steps of Prophecies are not one of them
test("the missions are those that the titles count, in the order of the story", () => {
  const all = missions(files.maps.maps, files.story);
  expect(perCampaign(all)).toEqual([["Prophecies", 25], ["Factions", 13], ["Nightfall", 20], ["Eye of the North", 11]]);
  const names = goalsIn(all).map((it) => it.name);
  expect(names).not.toContain("Ascalon Academy");
  expect(names.filter((it) => ["Zen Daijun", "Vizunah Square", "Imperial Sanctum"].includes(it))).toEqual(["Zen Daijun", "Vizunah Square", "Imperial Sanctum"]);
  expect(goalsIn(all).find((it) => it.name === "G.O.L.E.M.")?.step).toBe("genius-operated-living-enchanted-manifestation");
});

test("every elite has a class, and no skill that nobody can capture is in the list", () => {
  const all = [...elites(files.start.skills).values()].flat().map((it) => it.name);
  expect(all).toContain("Energy Surge");
  expect(all.filter((it) => /Blessing|Junundu|Togo/.test(it))).toEqual([]);
  expect(new Set(all.map(slugOf)).size).toBe(all.length);
});

test("only what is recorded as a whole can be compared, and the rest is named", () => {
  const { places, partly, unknown } = playable(game, goalsIn(vanquishes(files.maps.maps)), "hard");
  const names = (all: Goal[]) => all.map((it) => it.name);
  expect(names(places.map((it) => it.goal))).toContain("Wajjun Bazaar");
  expect(names(partly)).toContain("Arborstone");
  // 58 foes from farming in normal mode, and the wiki has 288
  expect(names(partly)).toContain("Verdant Cascades");
  expect(names(unknown)).toContain("Kessex Peak");
  expect(places.length + partly.length + unknown.length).toBe(136);
});

const spotOf = async (name: string, mode: "normal" | "hard" = "hard"): Promise<Spot> => {
  const goal = [...goalsIn(vanquishes(files.maps.maps)), ...goalsIn(missions(files.maps.maps, files.story))].find((it) => it.name === name)!;
  const place = game.facts.maps.find((it) => it.id === goal.map.id && !it.farm)!;
  return { goal, place, mode, teams: teamsFor(known, place, mode), measured: await loadTeams(goal.map.slug, mode) };
};
const about = (goes: Goes, more: Partial<About> = {}): About => ({ known, goes, have: EVERYTHING, mine: new Set(), players: waysToPlay(known), build: null, worth: null, ...more });

test("a known team has the result that was measured, also where fewer people can go", async () => {
  const [large, small] = [await spotOf("Wajjun Bazaar"), await spotOf("Sunqua Vale")];
  const [first] = large.measured!.teams;
  const option = optionOf(about({ known: first!.key }), large, {});
  expect(resultIn(option)).toMatchObject({ runs: first!.runs, cleared: first!.cleared, deaths: first!.deaths });
  const [other] = small.measured!.teams;
  const inSmall = optionOf(about({ known: other!.from!.key }), small, {});
  expect(resultIn(inSmall)?.runs).toBe(other!.runs);
  expect(inSmall.entry!.team.members).toHaveLength(mostOn(small.place));
  // One team is the same in both sizes
  const best = bestKnown([large, small], "maps");
  expect(new Set(best).size).toBe(best.length);
  expect(best).toContain(other!.from!.key);
});

test("a known team with another build for the player has not played yet, but it says what to expect", async () => {
  const spot = await spotOf("Wajjun Bazaar");
  const players = waysToPlay(known);
  const [measured] = spot.measured!.teams;
  const build = buildAt(game, players.find((it) => it.member.profession === "monk")!.key, players);
  const option = optionOf(about({ known: measured!.key }, { build }), spot, {});
  expect(resultIn(option)).toBeNull();
  expect(option).toMatchObject({ isOfOthers: false, before: { runs: measured!.runs } });
});

const bar = (name: string) => [skill(name).id, 0, 0, 0, 0, 0, 0, 0];
const own = team([player("monk", { skills: bar("Word of Healing") }), ...["Gwen", "Norgu", "Razah", "Olias", "Dunkoro"].map((name) => hero(name, { skills: bar("Energy Surge") }))], { name: "Mine" });
const YOURS: Goes = { yours: { team: own, where: "saved" } };
const namesOf = (it: { members: { name: string }[] }) => it.members.map(({ name }) => name);

test("where fewer can go, the heroes go along who did the most, and without runs the first ones", () => {
  // Damage and healing of you, Gwen, Norgu, Razah, Olias and Dunkoro
  const worth = [[0, 0], [10, 0], [50, 0], [5, 0], [40, 5], [1, 90]].map(([damage, healing]) => ({ damage: damage!, healing: healing! }));
  expect(namesOf(sized(own, 4, worth))).toEqual(["You", "Norgu", "Olias", "Dunkoro"]);
  expect(namesOf(sized(own, 4, null))).toEqual(["You", "Gwen", "Norgu", "Razah"]);
  expect(sized(own, 8, worth)).toBe(own);
});

test("one's own team has no result until it has played, and then the runs of the team finder count", async () => {
  const spot = await spotOf("Wajjun Bazaar");
  const before = optionOf(about(YOURS), spot, {});
  expect(resultIn(before)).toBeNull();
  expect(before.isOfOthers).toBe(true);
  expect(before.before.runs).toBe(spot.measured!.runs);
  expect(shelfOf(spot)).toBe("wajjun-bazaar hard");
  const result: Result = { runs: 5, cleared: 4, deaths: 1, seconds: 900, left: 0 };
  const after = optionOf(about(YOURS), spot, { [before.entry!.key]: { own: result, costs: [] } });
  expect(resultIn(after)).toEqual(result);
  expect(after.entry!.team).toMatchObject({ map: spot.place.id, mode: "hard" });
});

const made = (name: string, own: Partial<Result> | null, before: Partial<Result> = {}): Option => {
  const entry = own && { key: name, name, team: team([]), known: NOTHING, hint: NOTHING, own: { ...NOTHING, ...own }, costs: [], changes: [] };
  return { spot: { goal: { slug: name, name } } as Spot, entry, why: entry ? "" : "too many", before: { ...NOTHING, ...before }, isOfOthers: true };
};
const order = (all: Option[]) => inOrder(all).map((it) => it.spot.goal.name);

test("a lost run is worse than some deaths, and places without a run come last, by what others did there", () => {
  const all = [
    made("cannot go", null, { runs: 50, cleared: 50 }),
    made("nobody knows", {}),
    made("hard for others", {}, { runs: 50, cleared: 10 }),
    made("easy for others", {}, { runs: 50, cleared: 49 }),
    made("lost", { runs: 10, cleared: 2 }),
    made("won with deaths", { runs: 10, cleared: 10, deaths: 3 }),
    made("won", { runs: 10, cleared: 10, deaths: 1 }),
    made("won quickly", { runs: 10, cleared: 10, deaths: 1, seconds: 600 }, { runs: 50, cleared: 50 }),
    made("one lucky run", { runs: 1, cleared: 1 }),
  ];
  expect(order(all)).toEqual(["won", "won quickly", "one lucky run", "won with deaths", "lost", "easy for others", "hard for others", "nobody knows", "cannot go"]);
});

test("each place is played three times, and the best five ten times", () => {
  const all = Array.from({ length: 8 }, (_, at) => made(`place ${at}`, {}, { runs: 10, cleared: 10 - at }));
  // 5 x 10 and 3 x 3
  expect(leftToPlay(all)).toBe(59);
  expect(leftToPlay([made("measured", { runs: 10, cleared: 10 }), made("cannot go", null)])).toBe(0);
  expect(missingIn(made("some", { runs: 2, cleared: 1 }), 3)).toBe(1);
});
