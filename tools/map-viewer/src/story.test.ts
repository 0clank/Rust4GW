import { expect, test } from "vitest";
import { canBegin, wayOf } from "./story";
import type { MainQuest, WikiQuest } from "./world";

const step = (name: string, chapter: string, more: Partial<MainQuest> = {}): MainQuest => ({
  campaign: "Factions", chapter, profession: null, native: null, onlyIf: null, givers: [], quest: { name } as WikiQuest, ...more,
});
const ALL = [
  step("Monk begins", "Island", { profession: "monk", native: true }),
  step("Ranger begins", "Island", { profession: "ranger", native: true }),
  step("Welcome", "City", { native: false }),
  step("Mission", "City"),
  step("Forest", "Forest"),
  step("Back", "City"),
  step("Other", "City", { campaign: "Nightfall" }),
];
const names = (profession: string, began: boolean) =>
  wayOf(ALL, "Factions", profession, began).map(({ chapter, quests }) => [chapter, quests.map(({ quest }) => quest.name)]);

test("each class has its own quests, and those of all", () => {
  expect(names("monk", true)).toEqual([["Island", ["Monk begins"]], ["City", ["Mission"]], ["Forest", ["Forest"]], ["City", ["Back"]]]);
});

test("a character from another campaign joins later", () => {
  expect(names("monk", false)).toEqual([["City", ["Welcome", "Mission"]], ["Forest", ["Forest"]], ["City", ["Back"]]]);
});

test("a class begins only where the game has it", () => {
  expect(canBegin("Factions", "ritualist")).toBe(true);
  expect(canBegin("Prophecies", "ritualist")).toBe(false);
  expect(canBegin("Eye of the North", "monk")).toBe(false);
});
