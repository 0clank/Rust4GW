import { expect, test } from "vitest";
import { examples } from "../src/examples";
import { mistakes, putSkill, templateOf, withProfession, withSecondary, withTemplate } from "../src/rules";
import { readTemplate, writeTemplate } from "../src/template";
import { game, hero, mod, player, runes, skill, team } from "./facts";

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
  const found = (member: Parameters<typeof mistakes>[2]) => mistakes(game, team([member]), member).join(" ");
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
  const sword = { ...examples(game).find((it) => it.team.name === "Alone with a sword")!.team.members[0]!.main! };
  expect(found(player("mesmer", { main: sword }))).toContain("needs 9 Swordsmanship, and there are only 0");
});

test("the examples are teams that the game allows", () => {
  const all = examples(game);
  expect(all.filter((it) => it.fails).length).toBeGreaterThan(1);
  for (const { team: own } of all) {
    expect(game.facts.maps.some((it) => it.id === own.map)).toBe(true);
    for (const member of own.members) expect([own.name, member.name, mistakes(game, own, member)]).toEqual([own.name, member.name, []]);
  }
});
