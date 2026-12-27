import { expect, test } from "vitest";
import { marksOf } from "./kinds";
import type { WikiNpc, WikiQuest } from "./world";

const page = (services: string[], quests: WikiQuest[] = []): WikiNpc => ({ services, wares: [], quests, source: "" });
const quest = (gives: boolean, kind: string, ...professions: string[]): WikiQuest => ({
  name: "", gives, kind, campaign: null, repeatable: false, alone: false, master: false, before: [], after: [], steps: [], rewards: [], source: null,
  needs: [], classes: professions,
});

test("main quests, side quests and those that only go on there have marks of their own", () => {
  const all = { wiki: page([], [quest(true, "Primary quest"), quest(true, "Secondary quest"), quest(false, "Primary quest")]) };
  expect(marksOf(all, null)).toEqual({ layers: ["questsMain", "questsSide", "questsOn"], classes: [], isClassMain: false });
  expect(marksOf({ wiki: page([], [quest(false, "Primary quest")]) }, null).layers).toEqual(["questsOn"]);
  expect(marksOf({ wiki: null }, null).layers).toEqual([]);
});

test("a side quest of a class does not make its sign one of a main quest", () => {
  const trainer = { wiki: page([], [quest(true, "Primary quest"), quest(true, "Secondary quest", "monk")]) };
  expect(marksOf(trainer, null)).toEqual({ layers: ["questsMain", "questsSide", "questsClass"], classes: ["monk"], isClassMain: false });
});

test("a chosen class takes the marks of the others away", () => {
  const ludo = { wiki: page([], [quest(true, "Primary quest", "monk"), quest(true, "Primary quest", "ranger")]) };
  expect(marksOf(ludo, null)).toEqual({ layers: ["questsMain", "questsClass"], classes: ["monk", "ranger"], isClassMain: true });
  expect(marksOf(ludo, "monk").classes).toEqual(["monk"]);
  expect(marksOf(ludo, "assassin").layers).toEqual([]);
});
