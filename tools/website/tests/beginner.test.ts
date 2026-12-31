import { resolve } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase } from "../server/database";
import { lessonsOf, skillsToBuy } from "../src/beginner/buy";
import { teamOf } from "../src/beginner/made";
import { nextOf, startOf, stepsOf } from "../src/beginner/path";
import { PLACES, RESULTS } from "../src/beginner/results";
import { STAGES, STARTS, type Link, type Start } from "../src/beginner/steps";
import { BRINGS, PLAYERS, TEAMS, type TeamKey } from "../src/beginner/teams";
import { mistakes } from "../src/build-editor/rules";
import { TOLD } from "../src/flight/told";
import { slugOf, type Files } from "../src/site/data";
import { CLASSES } from "../src/site/words";
import { game, skill } from "./facts";

let files: Files;
beforeAll(async () => {
  files = await readDatabase(resolve(import.meta.dirname, "../../.."));
}, 60_000);

const KEYS = Object.keys(TEAMS) as TeamKey[];
const isElite = (name: string) => skill(name).elite;
const steps = STAGES.flatMap((it) => it.steps);

test("the game would take every team with every class", () => {
  expect(Object.keys(PLAYERS)).toEqual(CLASSES);
  const all = KEYS.flatMap((key) => CLASSES.flatMap((it) => teamOf(game, key, it).members.flatMap((member) => mistakes(game, member).map((wrong) => `${key}, ${it}, ${member.name}: ${wrong}`))));
  expect(all).toEqual([]);
});

test("the first teams have no elites and no upgrades, and the next one has the two that its stage tells about", () => {
  const elitesIn = (key: TeamKey) => CLASSES.flatMap((it) => teamOf(game, key, it).members.flatMap(({ skills }) => skills.flatMap((id) => (game.skills.get(id)?.elite ? game.skills.get(id)!.name : []))));
  expect([...elitesIn("early"), ...elitesIn("first")]).toEqual([]);
  expect(new Set(elitesIn("next"))).toEqual(new Set(["Word of Healing", "Energy Surge"]));
  const upgradesIn = (key: TeamKey) => teamOf(game, key, "monk").members.flatMap(({ armor }) => Object.values(armor).flatMap((it) => [it.rune, it.insignia].filter((mod) => mod !== null)));
  expect([...upgradesIn("early"), ...upgradesIn("first")]).toEqual([]);
});

test("whatever no hero brings is taught by the two trainers, for every class", () => {
  for (const key of KEYS) {
    for (const profession of CLASSES) {
      const wanted = skillsToBuy(key, profession, isElite);
      const taught = lessonsOf(files.sources, wanted).flatMap((it) => it.skills);
      expect(taught.toSorted(), `${key}, ${profession}`).toEqual(wanted.toSorted());
    }
  }
});

test("a skill of a hero is only for heroes, so whoever wants it on the own bar has to buy it", () => {
  // Koss brings Sever Artery, and nobody Gash
  expect(skillsToBuy("early", "monk", isElite)).not.toContain("Sever Artery");
  expect(skillsToBuy("early", "monk", isElite)).toContain("Gash");
  expect(skillsToBuy("early", "warrior", isElite)).toContain("Sever Artery");
  // Without Koss there is no warrior in the team
  expect(skillsToBuy("first", "monk", isElite)).not.toContain("Gash");
  for (const [hero, brought] of Object.entries(BRINGS)) {
    expect(game.facts.heroes.some((it) => it.name === hero), hero).toBe(true);
    for (const it of brought) expect(skill(it), it).toBeDefined();
  }
});

test("the bosses that the steps name have the elites", () => {
  const bosses = (name: string) => files.sources.captures[slugOf(name)]!.map((it) => `${it.name}, ${it.map.name}`);
  expect(bosses("Word of Healing")).toContain("Ziinfaun Lifeforce, Xaquang Skyway");
  expect(bosses("Energy Surge")).toContain("Milefaun Mindflayer, Mourning Veil Falls");
});

test("every link leads somewhere", () => {
  const known: Partial<Record<Link["to"], Set<string>>> = {
    quests: new Set(files.quests.quests.map((it) => it.slug)),
    campaign: new Set(files.story.campaigns.flatMap((it) => it.chapters.flatMap(({ parts }) => parts.map((part) => part.slug)))),
    tours: new Set(Object.keys(TOLD)),
    npcs: new Set(files.npcs.npcs.map((it) => it.slug)),
    foes: new Set(files.foes.foes.map((it) => it.slug)),
    "map-viewer": new Set(files.maps.maps.filter((it) => it.hasGround).map((it) => it.slug)),
  };
  const links = [...steps.flatMap((it) => it.links ?? []), ...PLACES.map(({ isMission, slug, name }): Link => ({ to: isMission ? "campaign" : "map-viewer", slug, name }))];
  expect(links.filter(({ to, slug }) => slug !== null && known[to] && !known[to].has(slug))).toEqual([]);
});

test("no step sends somebody to a quest that is only for characters of another campaign", () => {
  const PEOPLE: Record<Start, string> = { prophecies: "Tyrian", factions: "Canthan", nightfall: "Elonian" };
  const quests = new Map(files.quests.quests.map((it) => [it.slug, it]));
  const wrong = STARTS.flatMap(({ key }) =>
    stepsOf(key).flatMap(({ links = [] }) =>
      links.filter(({ to, slug }) => to === "quests" && quests.get(slug!)!.needs.some((it) => it.kind === "character" && !it.text.includes(PEOPLE[key]))).map((it) => `${key}: ${it.name}`),
    ),
  );
  expect(wrong).toEqual([]);
});

test("every step has a name of its own for the ticks", () => {
  expect(new Set(steps.map((it) => it.slug)).size).toBe(steps.length);
});

test("the next step is the first one that is left, without those that need something to be bought", () => {
  const all = stepsOf("factions");
  expect(nextOf("factions", new Set())?.slug).toBe("second-class-factions");
  expect(nextOf("factions", new Set(["second-class-factions", "zen-daijun"]))?.slug).toBe("minister-cho");
  const at = all.findIndex((it) => it.slug === "vekk-and-gwen");
  expect(nextOf("factions", new Set(all.slice(0, at).map((it) => it.slug)))?.slug).toBe("team-skills");
  expect(nextOf("factions", new Set(all.filter((it) => !it.needs).map((it) => it.slug)))).toBeNull();
});

test("the page opens where somebody has ticked last, unless the address says something else", () => {
  expect(startOf(null, new Set())).toBe("prophecies");
  expect(startOf(null, new Set(["town-crier", "koss", "mox"]))).toBe("nightfall");
  expect(startOf("factions", new Set(["koss"]))).toBe("factions");
  expect(startOf("cantha", new Set(["koss"]))).toBe("nightfall");
});

test("each team was played with each class at each place", () => {
  for (const { map, name } of PLACES) {
    expect(game.facts.maps.find((it) => it.id === map)?.name, String(map)).toContain(name);
    for (const key of KEYS) for (const it of CLASSES) expect(RESULTS.normal[key][map]?.[it]?.runs ?? 0, `${key}, ${name}, ${it}`).toBeGreaterThan(0);
  }
  expect(RESULTS.hard.runs).toBeGreaterThan(0);
});
