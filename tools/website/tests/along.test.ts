import { expect, test } from "vitest";
import { bossesBeside } from "../src/flight/along";

test("a flight tells of each boss of the map once, with how many are around", () => {
  const foe = (name: string, count: number, boss = false) => ({ name, count, boss });
  const groups = [
    { number: 1, x: 0, y: 0, foes: [foe("Warden", 2.4), foe("Seer", 1.8), foe("Tree", 1, true)] },
    { number: 2, x: 5_000, y: 0, foes: [foe("Lone", 1, true)] },
    { number: 3, x: 9_000, y: 0, foes: [foe("Warden", 3)] },
    { number: 4, x: 12_000, y: 100, foes: [foe("Known", 1, true)] },
  ];
  // The last one is already told as a danger
  expect(bossesBeside(groups, [{ is: "danger", at: [12_000, 0], title: "1. Known" }])).toEqual([
    { is: "boss", at: [0, 0], title: "Tree", text: "With 4 other foes." },
    { is: "boss", at: [5_000, 0], title: "Lone" },
  ]);
});
