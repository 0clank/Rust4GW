import { expect, test } from "vitest";
import { foeKinds } from "./foes";
import type { Foe } from "./world";

const foe = (name: string, level: number, boss = false) => ({ name, level, boss }) as Foe;

test("foes are counted over all groups, and bosses come last", () => {
  const groups = [
    { foes: [foe("Sun, the Quivering", 30, true), foe("Am Fah Healer", 26)] },
    { foes: [foe("Am Fah Marksman", 24), foe("Am Fah Marksman", 26)] },
  ];
  expect(foeKinds(groups).map(({ name, levels, isBoss, foes }) => [name, levels, isBoss, foes.length])).toEqual([
    ["Am Fah Marksman", "24 to 26", false, 2],
    ["Am Fah Healer", "26", false, 1],
    ["Sun, the Quivering", "30", true, 1],
  ]);
});
