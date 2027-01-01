import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { beforeAll, expect, test, vi } from "vitest";
import { knownFor } from "../server/known";
import type { Knows } from "../server/knows";
import { measuredFor, overallOf, standings } from "../server/overall";
import { preparedFiles } from "../server/prepared";
import { todayOf } from "../server/today";
import { loadMeasured, loadTeams } from "../src/measured/measured";
import type { Files } from "../src/site/data";
import { placeOf } from "../src/today/places";
import { beginOf, dayAfter, endOf, isDay, questDay, questsOf, ROTATIONS, ZAISHEN } from "../src/today/rotation";
import { timeLeft, whereIs } from "../src/today/today";
import { game } from "./facts";

let files: Pick<Files, "maps" | "foes" | "quests">;
let knows: Knows;
beforeAll(async () => {
  const prepared = preparedFiles(resolve(import.meta.dirname, "../../.."));
  const read = async (name: string) => JSON.parse(gunzipSync((await prepared(`${name}.json`))!.bytes).toString()) as never;
  files = { maps: await read("maps"), foes: await read("foes"), quests: await read("quests") };
  knows = {
    file: async <K extends keyof Files>(name: K) => files[name as "maps"] as Files[K],
    board: async () => null,
    overall: async (which) => {
      const known = await knownFor(game);
      return overallOf(null, known, await standings([], known, "v1"), which);
    },
    game: async () => game,
    known: () => knownFor(game),
    measured: loadTeams,
    tested: async (id) => (await measuredFor(await knownFor(game))).teams.get(id)?.team,
  };
}, 120_000);

// https://wiki.guildwars.com/wiki/Zq in December 2024, and https://wiki.guildwars.com/wiki/Daily_activities in the winter before
test.each([
  ["2023-11-29", "Warband of Brothers", "Fronis Irontoe", "Rhea's Crater"],
  ["2024-02-06", "Warband of Brothers", "Selvetarm", "Ascalon Foothills"],
  ["2024-12-21", "Thirsty River", "Ghial the Bone Dancer", "Riven Earth"],
  ["2024-12-25", "Nundu Bay", "Droajam, Mage of the Sands", "Sacnoth Valley"],
  ["2024-12-30", "The Great Northern Wall", "Urgoz", "Kessex Peak"],
])("the wiki has the same quests on %s", (day, mission, bounty, vanquish) => {
  expect(questsOf(day)).toEqual({ mission, bounty, vanquish });
});

test("the quests begin again after 69, 66 and 136 days, and are there before the first known day too", () => {
  expect(ZAISHEN.map((it) => new Set(ROTATIONS[it].names).size)).toEqual([69, 66, 136]);
  const { mission } = questsOf("2026-12-31");
  expect([questsOf(dayAfter("2026-12-31", 69)).mission, questsOf(dayAfter("2026-12-31", 1)).mission === mission]).toEqual([mission, false]);
  expect(questsOf("2010-01-01").vanquish).toBe(questsOf(dayAfter("2010-01-01", 136)).vanquish);
});

test("new quests come at 16:00 UTC, in summer and winter and at the end of a year", () => {
  expect(questDay(Date.parse("2026-12-31T15:59:59Z"))).toBe("2026-12-30");
  expect(questDay(Date.parse("2026-12-31T16:00:00Z"))).toBe("2026-12-31");
  expect(questDay(Date.parse("2027-01-01T15:00:00Z"))).toBe("2026-12-31");
  expect(questDay(Date.parse("2027-07-01T16:00:00Z"))).toBe("2027-07-01");
  expect(endOf("2026-12-31")).toBe(Date.parse("2027-01-01T16:00:00Z"));
  expect(endOf("2026-12-31")).toBe(beginOf("2027-01-01"));
});

test("only real days can be asked for", () => {
  expect(["2027-02-28", "2028-02-29"].every(isDay)).toBe(true);
  expect(["2027-02-30", "2027-13-01", "1999-01-01", "tomorrow", "2027-1-1", ""].some(isDay)).toBe(false);
});

test("each vanquish leads to one area with ground, and each mission to a mission or a map of Eye of the North", () => {
  const at = (kind: "mission" | "vanquish") => ROTATIONS[kind].names.map((name) => ({ name, ...placeOf(kind, name, files.maps.maps, files.foes) }));
  const vanquishes = at("vanquish");
  expect(vanquishes.filter(({ map }) => !map?.hasGround || map.what === "mission").map((it) => it.name)).toEqual([]);
  expect(new Set(vanquishes.map(({ map }) => map!.id)).size).toBe(136);
  const missions = at("mission");
  expect(missions.filter(({ map }) => !map?.hasGround).map((it) => it.name)).toEqual([]);
  expect(new Set(missions.map(({ map }) => map!.id)).size).toBe(69);
  // Where both have the same name
  expect(["mission", "vanquish"].map((it) => placeOf(it as "mission", "Raisu Palace", files.maps.maps, files.foes).map!.id)).toEqual([225, 233]);
});

test("each bounty says where to go, and only for one of them we know no foe", () => {
  const all = ROTATIONS.bounty.names.map((name) => ({ name, ...placeOf("bounty", name, files.maps.maps, files.foes) }));
  expect(all.filter((it) => it.where === "").map((it) => it.name)).toEqual([]);
  expect(all.filter((it) => it.targets.length === 0).map((it) => it.name)).toEqual(["The Iron Forgeman"]);
  const of = (name: string) => all.find((it) => it.name === name)!;
  // https://wiki.guildwars.com/wiki/Chung,_the_Attuned_(Zaishen_quest), and not where he is during another quest
  expect(of("Chung, the Attuned").where).toBe("The Undercity");
  expect(of("Khabuus")).toMatchObject({ where: "Bogroot Growths", levels: 2, map: { id: 615 } });
  // The area, not the mission
  expect(of("Royen Beastkeeper").map!.id).toBe(265);
  expect(of("Quansong Spiritspeak").map!.id).toBe(269);
  expect(of("The Four Horsemen").targets).toHaveLength(4);
});

test("a quest has the best team of its map, and the best one overall where nobody has recorded any foes", async () => {
  // Jaya Bluffs, Rotscale, and a mission that nobody has recorded
  let day = "2027-01-01";
  while (questsOf(day).mission !== "Dasha Vestibule") day = dayAfter(day);
  const [there, today, unknown] = await Promise.all([todayOf(knows, "2027-07-21"), todayOf(knows, "2026-12-31"), todayOf(knows, day)]);
  const vanquish = there.quests[2]!;
  const [best] = (await loadMeasured("jaya-bluffs"))!.teams;
  expect(vanquish).toMatchObject({ name: "Jaya Bluffs", map: { slug: "jaya-bluffs" }, isPlayable: true, team: { isFromHere: true, mode: "hard", result: { cleared: best!.cleared, runs: best!.runs } } });
  expect(vanquish.team!.members).toHaveLength(best!.classes.length);
  expect(vanquish.foes.length).toBeGreaterThan(100);
  expect(unknown.quests[0]).toMatchObject({ name: "Dasha Vestibule", page: "/campaign/dasha-vestibule", isPlayable: false, team: { isFromHere: false } });
  const bounty = today.quests[1];
  expect(bounty).toMatchObject({ name: "Rotscale", where: "Majesty's Rest", isAboutRight: true, targets: [{ slug: "rotscale", profession: "necromancer" }] });
  expect(bounty!.marks).toHaveLength(1);
});

test("a mission that we simulate has the best team of this mission, and not one for the map around it", async () => {
  let day = "2027-01-01";
  while (questsOf(day).mission !== "Zen Daijun") day = dayAfter(day);
  const [mission] = (await todayOf(knows, day)).quests;
  const measured = (await loadTeams("zen-daijun", "hard"))!.teams[0]!;
  expect(mission).toMatchObject({ map: { id: 213, slug: "zen-daijun" }, isPlayable: true, team: { isFromHere: true, mode: "hard", result: { runs: measured.runs, cleared: measured.cleared } } });
  expect(mission!.team!.members).toHaveLength(measured.classes.length);
});

test("says how long the quests are there and where they are", () => {
  expect([timeLeft(3 * 3_600_000 + 12 * 60_000), timeLeft(24 * 3_600_000), timeLeft(59_000), timeLeft(-5)]).toEqual(["3 h 12 min", "24 h", "1 min", "1 min"]);
  expect(whereIs({ name: "Khabuus", where: "Bogroot Growths", levels: 2 })).toBe("in Bogroot Growths, 2 levels");
  expect(whereIs({ name: "Raisu Palace", where: "Raisu Palace", levels: 1 })).toBe("");
});

test("without the leaderboards the quests are there all the same", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const { quests } = await todayOf({ ...knows, board: async () => Promise.reject(new Error("the database is away")) }, "2027-07-21");
  vi.restoreAllMocks();
  // The best teams of the mission and the vanquish are on leaderboards
  expect(quests.map((it) => [it.name, it.team === null])).toEqual([["Arborstone", true], ["Frostmaw the Kinslayer", false], ["Jaya Bluffs", true]]);
});
