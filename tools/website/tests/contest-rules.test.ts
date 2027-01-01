import { expect, test } from "vitest";
import type { Member } from "../src/build-editor/team";
import { wrongWith, type Rule } from "../src/contest/rules";
import { food, game, hero, player, skill, team } from "./facts";

const bar = (...names: string[]): number[] => Array.from({ length: 8 }, (_, at) => (names[at] ? skill(names[at]).id : 0));
const wrong = (rule: Rule, members: Member[], more = {}) => wrongWith(game, team(members, more), [rule]);

test("only so many heroes may come along", () => {
  const [gwen, koss] = [hero("Gwen"), hero("Koss")];
  expect(wrong({ is: "heroes", most: 1 }, [player("monk"), gwen])).toEqual([]);
  expect(wrong({ is: "heroes", most: 1 }, [player("monk"), gwen, koss])).toEqual(["2 heroes in the team, and only 1 may come along"]);
  expect(wrong({ is: "heroes", most: 0 }, [player("monk")])).toEqual([]);
  expect(wrong({ is: "heroes", most: 0 }, [player("monk"), gwen])).toEqual(["You have to go alone, and 1 hero is in the team"]);
});

test("a forbidden profession does not get in as the second one either", () => {
  const rule: Rule = { is: "without", profession: "monk" };
  expect(wrong(rule, [player("warrior"), hero("Gwen", { secondary: "ritualist" })])).toEqual([]);
  expect(wrong(rule, [player("warrior", { secondary: "monk" }), hero("Dunkoro"), hero("Gwen")])).toEqual(["You are a Monk", "Dunkoro is a Monk"]);
});

test("everybody has the same profession, whatever the second one is", () => {
  const rule: Rule = { is: "only", profession: "warrior" };
  expect(wrong(rule, [player("warrior", { secondary: "monk" }), hero("Koss", { secondary: "elementalist" })])).toEqual([]);
  expect(wrong(rule, [player("monk", { secondary: "warrior" }), hero("Koss")])).toEqual(["You are not a Warrior"]);
});

test("no profession is there twice", () => {
  const rule: Rule = { is: "all_different" };
  expect(wrong(rule, [player("monk", { secondary: "mesmer" }), hero("Gwen", { secondary: "monk" })])).toEqual([]);
  expect(wrong(rule, [player("mesmer"), hero("Koss"), hero("Gwen"), hero("Norgu")])).toEqual(["You, Gwen and Norgu have the same profession, Mesmer"]);
});

test("no elite skill is on any bar", () => {
  const rule: Rule = { is: "no_elites" };
  expect(wrong(rule, [player("mesmer", { skills: bar("Overload") })])).toEqual([]);
  expect(wrong(rule, [player("mesmer", { skills: bar("Overload") }), hero("Gwen", { skills: bar("Mistrust", "Energy Surge") })])).toEqual(["Gwen has the elite skill Energy Surge"]);
});

test("a bar has only so many skills, wherever they are on it", () => {
  const rule: Rule = { is: "skills", most: 2 };
  const [a, b, c] = [skill("Overload").id, skill("Mistrust").id, skill("Energy Surge").id];
  expect(wrong(rule, [player("mesmer", { skills: [0, a, 0, 0, 0, 0, 0, b] })])).toEqual([]);
  expect(wrong(rule, [player("mesmer", { skills: [0, a, 0, c, 0, 0, 0, b] })])).toEqual(["You have 3 skills, and 2 are allowed"]);
});

test("a skill is only on one bar, and empty places are not the same skill", () => {
  const rule: Rule = { is: "each_skill_once" };
  expect(wrong(rule, [player("mesmer", { skills: bar("Overload") }), hero("Gwen", { skills: bar("Mistrust") })])).toEqual([]);
  expect(wrong(rule, [player("mesmer", { skills: bar("Overload") }), hero("Gwen", { skills: bar("Mistrust", "Overload") })])).toEqual(["You and Gwen have the same skill, Overload"]);
});

test("neither consumables nor summoning stones", () => {
  const rule: Rule = { is: "no_consumables" };
  const members = [player("monk")];
  expect(wrong(rule, members)).toEqual([]);
  const why = ["The team uses consumables or summoning stones"];
  expect(wrong(rule, members, { consumables: [food("Birthday Cupcake")] })).toEqual(why);
  expect(wrong(rule, members, { stones: ["Legionnaire Summoning Crystal"] })).toEqual(why);
});

test("all rules count", () => {
  const rules: Rule[] = [{ is: "heroes", most: 0 }, { is: "without", profession: "mesmer" }];
  expect(wrongWith(game, team([player("monk"), hero("Gwen")]), rules)).toHaveLength(2);
});
