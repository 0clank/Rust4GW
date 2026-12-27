import { expect, test } from "vitest";
import { examples } from "../src/build-editor/examples";
import { mistakes, putSkill, templateOf, warningsOf, weakness, withProfession, withSecondary, withTemplate, withUses } from "../src/build-editor/rules";
import type { Held, Member, Use } from "../src/build-editor/team";
import { readTemplate, writeTemplate } from "../src/build-editor/template";
import { game, held, hero, mod, player, runes, skill, team } from "./facts";

// JadeBrotherhood.au3: JB_HERO_SKILLBAR is for General Morgahn. The other one is from Warden.au3
const MORGAHN = "OQijEqmMKODbe8O2Efjrx0bWMA";
const CODES = [MORGAHN, "OQMT844QZqe4ualIXsvgmcHUeAA"];

test("a template brings professions, attributes and skills", () => {
  const morgahn = withTemplate(game, hero("General Morgahn"), MORGAHN);
  expect(morgahn.secondary).toBe("ritualist");
  expect(morgahn.points).toEqual({ "Restoration Magic": 10, Command: 12, Leadership: 8 });
  expect(morgahn.skills.slice(0, 3).map((id) => game.skillName(id))).toEqual([
    "Vocal Was Sogolon",
    '"Incoming!"',
    '"Fall Back!"',
  ]);
});

test("codes are written as the game writes them", () => {
  // The game can add letters that say nothing
  const short = (code: string) => code.replace(/A+$/, "");
  for (const code of CODES) expect(short(writeTemplate(readTemplate(code)))).toBe(short(code));
  expect(short(templateOf(game, withTemplate(game, hero("General Morgahn"), MORGAHN)))).toBe(short(MORGAHN));
});

test("a template that does not fit says why", () => {
  expect(() => withTemplate(game, hero("Gwen"), MORGAHN)).toThrow("This is a template for the Paragon, and Gwen is a Mesmer");
  expect(() => withTemplate(game, player("monk"), "OQijEqmMKODbe8O2Efjr")).toThrow("end of the template code is missing");
  expect(() => withTemplate(game, player("monk"), "PQijEqmMKODbe8O2Efjrx0bWMA")).toThrow("not the code of a skill template");
});

test("a skill that is on the bar already changes places", () => {
  const [a, b] = [skill("Shelter"), skill("Union")];
  let member = putSkill(game, player("ritualist"), 0, a);
  member = putSkill(game, member, 1, b);
  member = putSkill(game, member, 1, a);
  expect(member.skills.slice(0, 3)).toEqual([b.id, a.id, 0]);
});

test("a skill of a third profession brings it as the second one, and frees the points of the old one", () => {
  const before = player("ritualist", { secondary: "monk", points: { Communing: 9, "Healing Prayers": 9 } });
  const after = putSkill(game, before, 0, skill("Energy Surge"));
  expect(after.secondary).toBe("mesmer");
  expect(after.points).toEqual({ Communing: 9 });
});

test("the primary attribute is lost with the profession", () => {
  const before = player("mesmer", { secondary: "monk", points: { "Fast Casting": 12, "Domination Magic": 12 } });
  const after = withProfession(game, { ...before, armor: runes("Superior Fast Casting", "Vitae") }, "monk");
  expect(after.secondary).toBe(null);
  expect(after.points).toEqual({});
  expect([after.armor.head.rune, after.armor.chest.rune]).toEqual([null, mod("Vitae")]);
  expect(withSecondary(game, after, "mesmer").secondary).toBe("mesmer");
});

test("says what the game would not allow", () => {
  const found = (member: Member) => mistakes(game, member).join(" ");
  const bar = (...names: string[]) => Array.from({ length: 8 }, (_, at) => (names[at] ? skill(names[at]).id : 0));
  expect(found(player("mesmer", { skills: bar("Energy Surge", "Panic") }))).toContain("Only one elite skill");
  expect(found(hero("Gwen", { skills: bar('"Finish Him!"') }))).toContain(
    "Heroes cannot use PvE-only skills",
  );
  expect(found(player("mesmer", { skills: bar("Shelter") }))).toContain("Shelter is a skill of the Ritualist");
  // 97 points for 12 ranks: https://wiki.guildwars.com/wiki/Attribute_point
  const points = { "Domination Magic": 12, "Fast Casting": 12, "Inspiration Magic": 3 };
  expect(found(player("mesmer", { points }))).toBe("");
  expect(found(player("mesmer", { points: { ...points, "Inspiration Magic": 4 } }))).toContain("204 attribute points");
  expect(found(player("mesmer", { armor: runes("Minor Communing") }))).toContain("only for the Ritualist");
});

// https://wiki.guildwars.com/wiki/Requirement, https://wiki.guildwars.com/wiki/Shield and https://wiki.guildwars.com/wiki/Focus_item
test("a weapon, a shield and a focus without the rank are allowed, but are worth less", () => {
  const of = (main: Held, off: Held, points = {}) => {
    const member = player("mesmer", { main, off, points });
    const numbers = game.numbers(team([member]), member);
    const less = [main, off].map((it) => weakness(game, it, numbers.ranks));
    return { less, numbers, mistakes: mistakes(game, member) };
  };
  const [sword, shield] = [held("sword", "Swordsmanship"), held("shield", "Tactics")];
  expect(of(sword, shield).less).toEqual([
    "The sword does 5 to 7 damage instead of 15 to 22. It needs 9 Swordsmanship, and the rank is 0.",
    "The shield gives 8 armor instead of 16. It needs 9 Tactics, and the rank is 0.",
  ]);
  expect(of(sword, shield).mistakes).toEqual([]);
  const [wand, focus] = [held("wand", "Fast Casting"), held("focus", "Domination Magic")];
  const energy = (rank: number) => of(wand, focus, { "Domination Magic": rank, "Fast Casting": 9 });
  expect(energy(8).less).toEqual([null, "The focus gives 6 energy instead of 12. It needs 9 Domination Magic, and the rank is 8."]);
  expect(energy(9).less).toEqual([null, null]);
  expect(energy(9).numbers.energy.total - energy(8).numbers.energy.total).toBe(6);
});

test("each use and each skill has one weapon set", () => {
  const set = (uses: Use[], skills: number[]) => ({ main: null, off: null, uses, skills });
  const member = player("monk", { otherSets: [set(["spells", "danger"], [1, 2]), set([], [3])] });
  const changed = withUses(member, 2, { uses: ["danger"], skills: [2, 3] });
  expect(changed.otherSets).toEqual([set(["spells"], [1]), set(["danger"], [2, 3])]);
});

test("a shield beside a staff is a mistake in every weapon set", () => {
  const beside = { main: held("staff", "Healing Prayers"), off: held("shield", "Tactics"), uses: [], skills: [] };
  const alone = { ...beside, off: null };
  expect(mistakes(game, player("monk", { otherSets: [alone, beside] }))).toEqual([
    "Nothing fits beside a staff in weapon set 3, which needs both hands.",
  ]);
});

test("the examples are teams that the game allows", () => {
  const all = examples(game);
  expect(all.filter((it) => it.fails).length).toBeGreaterThan(1);
  for (const { team: own } of all) {
    expect(game.facts.maps.some((it) => it.id === own.map)).toBe(true);
    for (const member of own.members) expect([own.name, member.name, mistakes(game, member)]).toEqual([own.name, member.name, []]);
  }
});

test("a team that is too large for its map, and what is wrong with a member", () => {
  const map = game.facts.maps.find((it) => it.party === 8)!;
  const heroes = game.facts.heroes.slice(0, 7).map((it) => hero(it.name));
  const full = team([player("warrior"), ...heroes], { map: map.id });
  expect(warningsOf(game, full).wrong).toEqual([]);

  const elites = [skill("Energy Surge").id, skill("Panic").id];
  const ninth = player("mesmer", { name: "Ninth", skills: [...elites, 0, 0, 0, 0, 0, 0] });
  const { wrong } = warningsOf(game, { ...full, members: [...full.members, ninth] });
  expect(wrong).toEqual([`Only 8 can go into ${map.name}, and this team has 9`, "Ninth: Only one elite skill is allowed, and there are 2."]);
});
