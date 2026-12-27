import { expect, test } from "vitest";
import type { Danger } from "../src/measured/measured";
import type { SkillOf } from "../src/site/data";
import { adviceOf, namesOf } from "../src/vanquish-guide/advice";

const skill = (name: string, type: string, more: Partial<SkillOf> = {}): [string, SkillOf] => [name, { name, type, profession: null, elite: false, isForPlayers: true, ...more }];
const skills = new Map([
  skill("Meteor Shower", "spell", { cast: 5, area: "adjacent", does: ["knock_down"] }),
  skill("Backbreaker", "hammer attack", { does: ["knock_down"] }),
  skill("Conjure Flame", "enchantment spell", { cast: 0.25 }),
  skill("Faintheartedness", "hex spell", { cast: 0.75, does: ["Weakness"] }),
  skill("Ancestors' Rage", "skill", { cast: 0.25, area: "adjacent" }),
]);
const kinds = new Map([
  ["Knight", { profession: "warrior", skills: ["Backbreaker"] }],
  ["Mage", { profession: "elementalist", skills: ["Meteor Shower", "Conjure Flame"] }],
  ["Shaman", { profession: "ritualist", skills: ["Ancestors' Rage"] }],
]);
const danger = (skills: Danger["skills"], more: Partial<Danger> = {}): Danger => ({ group: 1, at: [0, 0], foes: [["Knight", 3], ["Mage", 1]], boss: null, deaths: 10, wipes: 0, by: [["Knight", 1]], skills, ...more });
const advice = (...of: Parameters<typeof danger>) => Object.values(adviceOf(danger(...of), skills, kinds));

test("a slow spell is interrupted, and one that hits many needs room", () => {
  expect(advice([["Meteor Shower", 0.6], ["", 0.1]])).toEqual(["Meteor Shower knocks down everybody close by.", "Interrupt Meteor Shower, it takes 5 s, and stand apart."]);
});

test("whoever mostly hits without skills is blocked", () => {
  expect(advice([["", 0.7], ["Backbreaker", 0.2]])).toEqual(["Plain attacks do 70% of the harm. Backbreaker knocks its target down.", 'Block or blind the Knight, and bring "Don\'t Trip!".']);
  // A mage without skills is not
  expect(advice([["", 0.9]], { by: [["Mage", 1]] })).toEqual(["Plain attacks do 90% of the harm.", ""]);
});

test("quick spells are taken away, or whoever has them dies first", () => {
  expect(advice([["Conjure Flame", 0.4], ["Faintheartedness", 0.3]])).toEqual([
    "Conjure Flame does 40% of the harm. Faintheartedness causes Weakness.",
    "Take the enchantment Conjure Flame away, and remove the hex Faintheartedness.",
  ]);
  expect(advice([["Ancestors' Rage", 0.5]], { by: [["Shaman", 1]] })[1]).toBe("Kill the Shaman first, and stand apart.");
  expect(advice([["Ancestors' Rage", 0.5]], { by: [["Shaman", 1]], boss: "Shaman" })[1]).toBe("Kill Shaman first, and stand apart.");
});

test("a group has the name of its boss, or of most of its foes", () => {
  expect(namesOf(danger([]))).toEqual({ name: "3 Knights", others: "with Mage" });
  expect(namesOf(danger([], { boss: "Mage" }))).toEqual({ name: "Mage", others: "with 3 Knights" });
});
