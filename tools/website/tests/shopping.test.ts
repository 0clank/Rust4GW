import { resolve } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase } from "../server/database";
import type { Sources } from "../src/shopping-list/sources";
import { slugOf } from "../src/site/data";
import { game, mod } from "./facts";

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
    ["Mallus Funo", "Dragon's Gullet"],
    ["Moles Quibus", "Hell's Precipice"],
  ]);
  for (const [skill, all] of Object.entries(sources.captures)) {
    expect(new Set(all.map((it) => `${it.slug} ${it.map.id}`)).size, skill).toBe(all.length);
    expect(all.map((it) => it.effort), skill).toEqual(all.map((it) => it.effort).sort((a, b) => a - b));
  }
});

test("every rune and insignia has a price, and there is a trader in a town", () => {
  const all = game.facts.upgrades.filter((it) => it.kind === "runes" || it.kind === "insignias");
  expect(all.filter((it) => !(sources.prices[it.mod]! > 0)).map((it) => it.name)).toEqual([]);
  expect(sources.prices[mod("Superior Vigor")]).toBeGreaterThan(sources.prices[mod("Minor Vigor")]!);
  const towns = sources.runeTraders.flatMap((at) => sources.sellers[at]!.towns.map((it) => sources.towns[it]!));
  expect(towns.filter((it) => it.effort === 0).map((it) => it.name)).toEqual(expect.arrayContaining(["Kaineng Center", "Kamadan, Jewel of Istan", "Lion's Arch"]));
});
