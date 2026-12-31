import { resolve } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase } from "../server/database";
import type { Capture, Sources } from "../src/shopping-list/sources";
import { huntsFor, lessonsFor } from "../src/shopping-list/stops";
import { slugsOf, wantedOf } from "../src/shopping-list/wanted";
import { slugOf } from "../src/site/data";
import { game, hero, mod, player, runes, skill, team } from "./facts";

let sources: Sources;
beforeAll(async () => {
  sources = (await readDatabase(resolve(import.meta.dirname, "../../.."))).sources;
}, 60_000);

const teachers = (skill: string) => (sources.taught[slugOf(skill)] ?? []).map((at) => sources.sellers[at]!);
const teach = (skill: string) => teachers(skill).map((it) => it.name);
const townsOf = (skill: string, teacher: string) => teachers(skill).find((it) => it.name === teacher)!.towns.map((at) => sources.towns[at]!);

test("every skill that a team can have is from somewhere", () => {
  const known = { ...sources.taught, ...sources.quests, ...sources.captures };
  expect(game.facts.skills.filter((it) => !known[slugOf(it.name)]).map((it) => it.name)).toEqual([]);
});

// https://wiki.guildwars.com/wiki/Dakk, https://wiki.guildwars.com/wiki/Michiko and https://wiki.guildwars.com/wiki/Zendeht say it in words
test("a trainer also teaches what the wiki only says in words", () => {
  expect(teach("Shock")).toEqual(["Dakk"]);
  expect(teach("Flare")).toEqual(expect.arrayContaining(["Dakk", "Michiko", "Zendeht", "Sir Bertran"]));
  // Michiko does not have this one, and Dakk has none from Factions
  expect(teach("Vengeful Weapon")).not.toContain("Michiko");
  expect(teach("Vengeful Weapon")).not.toContain("Dakk");
});

// https://wiki.guildwars.com/wiki/Kurzick_Bureaucrat and https://wiki.guildwars.com/wiki/Lightbringer%27s_Gaze
test("a skill for a title is from whoever gives it to that side", () => {
  expect(teach("Triple Shot (Kurzick)")).toEqual(["Kurzick Bureaucrat"]);
  expect(teach("Triple Shot (Luxon)")).toEqual(["Luxon Scavenger"]);
  expect(townsOf("Lightbringer's Gaze", "Seeker of Whispers").map((it) => it.name)).toEqual(["Chantry of Secrets"]);
});

// https://wiki.guildwars.com/wiki/Hero_skill_trainer: https://wiki.guildwars.com/wiki/Pikin is one, and https://wiki.guildwars.com/wiki/Tohn is not
test("who wants hero skill points is told from who wants gold", () => {
  expect(teachers("Necrosis").map((it) => it.forHeroPoints)).toEqual([true, true, true]);
  expect(teachers("Flare").find((it) => it.name === "Tohn")!.forHeroPoints).toBe(false);
});

test("the easiest town is the first one, and nobody is sent to where one cannot be", () => {
  expect(townsOf("Flare", "Michiko")).toEqual([{ name: "Kaineng Center", map: "kaineng-center", effort: 0 }]);
  const names = sources.towns.map((it) => it.name);
  expect(names.filter((it) => /pre-Searing|Sunspears in/.test(it))).toEqual([]);
  // Of the elementalists before the Searing: https://wiki.guildwars.com/wiki/Elementalist_Test
  expect(Object.values(sources.quests).flat().map((it) => it.name)).not.toContain("Elementalist Test");
});

// https://wiki.guildwars.com/wiki/A_Hunter%27s_Pride
test("a skill from a quest says who gives the quest, and where", () => {
  expect(sources.quests["ursan-blessing"]).toEqual([{ slug: "a-hunters-pride", name: "A Hunter's Pride", from: "Hogni Truthseeker", at: "Drakkar Lake" }]);
});

// https://wiki.guildwars.com/wiki/Panic and https://wiki.guildwars.com/wiki/Energy_Surge
test("an elite has its bosses, each once on a map and the surest one first", () => {
  expect(sources.captures.panic!.map((it) => [it.name, it.map.name])).toEqual([
    ["Moles Quibus", "Hell's Precipice"],
    // Only during The Titan Source
    ["Mallus Funo", "Dragon's Gullet"],
  ]);
  for (const [skill, all] of Object.entries(sources.captures)) {
    expect(new Set(all.map((it) => `${it.slug} ${it.map.id}`)).size, skill).toBe(all.length);
    const first = all.findIndex((it) => !it.isSure);
    if (first >= 0) expect(all.slice(first).filter((it) => it.isSure), skill).toEqual([]);
  }
});

test("every skill that is no elite is from a trainer or a quest", () => {
  const all = game.facts.skills.filter((it) => !it.elite).map((it) => ({ slug: slugOf(it.name), skill: it, by: [0] }));
  const { quests } = lessonsFor(sources, all);
  expect(quests.filter((it) => it.quests.length === 0).map((it) => it.wanted.skill.name)).toEqual([]);
});

test("every rune and insignia has a price, and there is a trader in a town", () => {
  const all = game.facts.upgrades.filter((it) => it.kind === "runes" || it.kind === "insignias");
  expect(all.filter((it) => !(sources.prices[it.mod]! > 0)).map((it) => it.name)).toEqual([]);
  expect(sources.prices[mod("Superior Vigor")]).toBeGreaterThan(sources.prices[mod("Minor Vigor")]!);
  const towns = sources.runeTraders.flatMap((at) => sources.sellers[at]!.towns.map((it) => sources.towns[it]!));
  expect(towns.filter((it) => it.effort === 0).map((it) => it.name)).toEqual(expect.arrayContaining(["Kaineng Center", "Kamadan, Jewel of Istan", "Lion's Arch"]));
});

const bar = (...names: string[]) => names.map((it) => skill(it).id);
const wantedBy = (...members: Parameters<typeof team>[0]) => wantedOf(game, team(members));

test("a team needs each skill once, and its elites apart from the others", () => {
  const { elites, skills } = wantedBy(player("mesmer", { skills: [...bar("Panic", "Empathy"), 0] }), hero("Gwen", { skills: bar("Empathy", "Panic", "Backfire") }));
  expect(elites.map((it) => [it.slug, it.by])).toEqual([["panic", [0, 1]]]);
  expect(skills.map((it) => [it.slug, it.by])).toEqual([
    ["backfire", [1]],
    ["empathy", [0, 1]],
  ]);
});

test("a rune is ticked for whoever wears it, and once for each piece of armor", () => {
  const armor = runes("Superior Vigor", "Vitae", null, "Vitae");
  armor.head.insignia = mod("Survivor", "insignias");
  const { upgrades } = wantedBy(player("mesmer", { armor }), hero("Gwen", { armor: runes("Vitae") }));
  expect(upgrades.map((it) => [it.name, slugsOf(it)])).toEqual([
    ["Survivor Insignia", ["you-mesmer.survivor-insignia"]],
    ["Rune of Superior Vigor", ["you-mesmer.rune-of-superior-vigor"]],
    ["Rune of Vitae", ["you-mesmer.rune-of-vitae", "you-mesmer.rune-of-vitae.2", "gwen.rune-of-vitae"]],
  ]);
});

test("the same runes on other pieces of armor are the same runes", () => {
  const [one, other] = [runes("Superior Vigor", "Vitae"), runes(null, "Vitae", null, null, "Superior Vigor")].map((armor) => wantedBy(hero("Gwen", { armor })).upgrades.flatMap(slugsOf));
  expect(one).toEqual(other);
});

/** A small world, so that the shortest ways can be seen. */
const boss = (name: string, map: number, effort = 0): Capture => ({ name, slug: slugOf(name), map: { id: map, slug: `map-${map}`, name: `Map ${map}`, region: "Ascalon" }, words: "always there", effort, isSure: effort === 0 });
const small = (more: Partial<Sources>): Sources => ({ towns: [], sellers: [], taught: {}, quests: {}, captures: {}, runeTraders: [], prices: {}, ...more });

test("nobody is sent to a boss that is only there in a quest if another one always is", () => {
  const { elites } = wantedBy(player("mesmer", { skills: bar("Panic") }), hero("Gwen", { skills: bar("Energy Surge") }), hero("Norgu", { skills: bar("Ineptitude") }));
  const captures = { panic: [boss("Sure", 1), boss("In a quest", 2, 1)], "energy-surge": [boss("There", 2)], ineptitude: [boss("Only in a quest", 3, 1)] };
  const { maps } = huntsFor(small({ captures }), elites);
  expect(maps.flatMap((it) => it.elites.map(({ boss }) => boss.name)).sort()).toEqual(["Only in a quest", "Sure", "There"]);
});

test("the elites are hunted on as few maps as possible, each from its surest boss there", () => {
  const { elites } = wantedBy(player("mesmer", { skills: bar("Panic") }), hero("Gwen", { skills: bar("Energy Surge") }), hero("Norgu", { skills: bar("Ineptitude") }));
  const captures = {
    panic: [boss("Near", 1), boss("Both", 2)],
    "energy-surge": [boss("Sure", 2), boss("Seldom", 2, 3)],
    ineptitude: [boss("Alone", 3)],
  };
  const { maps: hunts } = huntsFor(small({ captures }), elites);
  expect(hunts.map(({ map, elites }) => [map.name, elites.map((it) => [it.wanted.skill.name, it.boss.name])])).toEqual([
    ["Map 2", [["Energy Surge", "Sure"], ["Panic", "Both"]]],
    ["Map 3", [["Ineptitude", "Alone"]]],
  ]);
  expect(hunts[0]!.elites[1]!.others.map((it) => it.name)).toEqual(["Near"]);
});

const lessons = small({
  towns: [
    { name: "Here", map: null, effort: 0 },
    { name: "There", map: null, effort: 1 },
  ],
  sellers: [
    { slug: "teacher", name: "Teacher", towns: [0], forHeroPoints: false },
    { slug: "master", name: "Master", towns: [1], forHeroPoints: false },
  ],
  taught: { empathy: [0, 1], backfire: [1] },
});
const named = ({ towns, quests }: ReturnType<typeof lessonsFor>) => ({
  towns: towns.map((it) => [it.town.name, it.sellers.map(({ seller, skills }) => [seller.name, skills.map((one) => one.wanted.skill.name)])]),
  quests: quests.map((it) => [it.wanted.skill.name, it.quests.map((quest) => quest.name)]),
});

test("the skills are learned in as few towns as possible, and the others say where else", () => {
  const { skills } = wantedBy(hero("Gwen", { skills: bar("Empathy", "Backfire") }));
  const own = lessonsFor(lessons, skills);
  expect(named(own)).toEqual({ towns: [["There", [["Master", ["Backfire", "Empathy"]]]]], quests: [] });
  expect(own.towns[0]!.sellers[0]!.skills[1]!.others).toEqual([{ seller: lessons.sellers[0], town: lessons.towns[0] }]);
});

test("a skill that no trainer and no boss has says which quest gives it", () => {
  const { elites, skills } = wantedBy(player("warrior", { skills: bar("Ursan Blessing", "Ear Bite") }));
  const quest = (name: string) => [{ slug: slugOf(name), name, from: "Hunter", at: "Hall" }];
  const from = small({ quests: { "ursan-blessing": quest("Hunt"), "ear-bite": quest("Throwdown") } });
  expect(named(lessonsFor(from, skills))).toEqual({ towns: [], quests: [["Ear Bite", ["Throwdown"]]] });
  expect(huntsFor(from, elites)).toEqual({ maps: [], quests: [{ wanted: elites[0], quests: quest("Hunt") }] });
});
