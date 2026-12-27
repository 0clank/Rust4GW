import { expect, test } from "vitest";
import { questsOf } from "./quests";
import type { WikiQuest } from "./world";

const quest = (name: string, more: Partial<WikiQuest> = {}): WikiQuest => ({
  name, gives: false, kind: "Secondary quest", campaign: null, repeatable: false, alone: false, master: false,
  needs: [], classes: [], before: [], after: [], steps: [], rewards: [], source: null, ...more,
});

const need = (kind: string, text: string) => ({ kind, text });

test("a quest tells before it is opened whether it is a main quest and who can do it", () => {
  const [main, side] = questsOf([
    quest("Main", { gives: true, kind: "Primary quest", needs: [need("profession", "monk"), need("level", "Level 6 or higher")] }),
    quest("Side", { needs: [need("profession", "monk"), need("profession", "ranger")] }),
  ]);
  expect(main!.short).toBe("Main quest, Monk, Level 6 or higher, starts here");
  expect(side!.short).toBe("Side quest, Monk or ranger");
});

test("quests that start here come first, and main quests before the others", () => {
  const names = questsOf([
    quest("a"), quest("b", { kind: "Primary quest" }), quest("c", { gives: true }), quest("d", { gives: true, kind: "Primary quest" }),
  ]).map(({ name }) => name);
  expect(names).toEqual(["d", "c", "b", "a"]);
});

test("what it takes, what comes before and after, and the reward are told", () => {
  const [told] = questsOf([quest("One", {
    alone: true,
    needs: [need("hero", "Koss"), need("character", "Elonian character")],
    before: ["Zero"],
    after: ["Two", "Three"],
    rewards: [{ what: "Experience", amount: 1500, onlyIf: null }, { what: "Axe Rake", amount: 1, onlyIf: "warrior" }],
  })]);
  expect(told!.facts).toEqual([
    { title: "Needs", rows: ["Elonian character", "Koss in the party", "Without a party"] },
    { title: "Comes after", rows: ["Zero"] },
    { title: "Follow-up", rows: ["Two", "Three"] },
    { title: "Reward", rows: ["1,500 Experience", "Axe Rake (warrior)"] },
  ]);
});

test("a mission, about which nothing is known, is only a name", () => {
  expect(questsOf([quest("Vizunah Square", { kind: null })])).toEqual([{ name: "Vizunah Square", short: "", facts: [], source: null }]);
});
