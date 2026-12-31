import { expect, test } from "vitest";
import { aboutMap, foesElsewhere, inOrder, levelOf, titleOfMap, whatOf, whatOutpost, type MapEntry } from "./names";

const map = (id: number, name: string, what: MapEntry["what"], foes: number, landscape: number | null = 1): MapEntry =>
  ({ id, name, what, foes, landscape, hasGround: true });

test("a mission and the area with its name are told apart", () => {
  const both = new Set(["Explorable area", "Mission"]);
  expect(whatOf("Nahpui Quarter Explorable", ["Nahpui Quarter"], new Set())).toBe("area");
  expect(whatOf("Nahpui Quarter", ["Nahpui Quarter Explorable"], both)).toBe("mission");
  expect(whatOf("Augury Rock", ["Augury Rock Mission"], new Set(["Mission"]))).toBe("outpost");
  // The mission of this one has another name in the game
  expect(whatOf("Haiju Lagoon", [], both)).toBe("area");
  expect(whatOf("Ran Musu Gardens", [], new Set())).toBeNull();
});

test("the outpost of a mission is the mission too, unless that has another number", () => {
  const isMission = new Set(["Mission"]);
  // Imperial Sanctum
  expect(whatOutpost("mission", ["Imperial Sanctum Explorable"], isMission)).toBe("mission");
  // Divinity Coast: the area with its name has no number of its own
  expect(whatOutpost("mission", [], new Set(["Explorable area", "Mission"]))).toBe("mission");
  // Augury Rock
  expect(whatOutpost("mission", ["Augury Rock Mission"], isMission)).toBe("mission outpost");
  // Amatz Basin: the database has no mission of this name from the wiki
  expect(whatOutpost("mission", [], new Set())).toBe("mission outpost");
  // Seitung Harbor, where a mission of a festival begins
  expect(whatOutpost("outpost", [], isMission)).toBe("outpost");
});

test("of maps with the same name the one with foes comes first", () => {
  const all = [map(216, "Nahpui Quarter", "mission", 0), map(265, "Nahpui Quarter", "area", 111), map(31, "Jaya Bluffs", "area", 0)];
  expect(all.sort(inOrder).map(titleOfMap)).toEqual([
    "Jaya Bluffs (31), area", "Nahpui Quarter (265), area, 111 foes", "Nahpui Quarter (216), mission",
  ]);
  expect(all.map(aboutMap)).toEqual(["area, 31", "area, 111 foes, 265", "mission, 216"]);
  // Here the visit was one of the mission
  expect([map(246, "Zen Daijun", "area", 0), map(213, "Zen Daijun", "mission", 5)].sort(inOrder)[0]!.id).toBe(213);
});

test("an area comes before the town with its name", () => {
  const all = [map(303, "Cavalon", "outpost", 0), map(193, "Cavalon", "town", 0), map(1, "Cavalon", "area", 0)];
  expect(all.sort(inOrder).map(titleOfMap)).toEqual(["Cavalon (1), area", "Cavalon (193), town", "Cavalon (303), outpost"]);
});

test("a map without foes points to those on the same ground", () => {
  const all = [map(216, "Nahpui Quarter", "mission", 0), map(265, "Nahpui Quarter", "area", 111), map(9, "Far", "area", 3, 2), map(8, "Unplaced", null, 0, null), map(7, "Too", null, 4, null)];
  expect(foesElsewhere(216, all).map(({ id }) => id)).toEqual([265]);
  expect(foesElsewhere(265, all)).toEqual([]);
  expect(foesElsewhere(8, all)).toEqual([]);
});

test("the levels of a dungeon are told apart, and maps that the program calls differently have the name of the wiki", () => {
  expect(levelOf(581, "Shards of Orr Lvl 1")).toEqual({ name: "Shards of Orr", level: 1 });
  expect(levelOf(668, "Warbands of Brothers Lvl 3")).toEqual({ name: "Warband of Brothers", level: 3 });
  expect(levelOf(881, "Map")).toEqual({ name: "Tunnels of the Forsaken", level: 2 });
  expect(levelOf(482, "Bjora Marches")).toEqual({ name: "Bjora Marches", level: null });
  // The guild hall itself, its outpost and a battle there
  expect([levelOf(355, "Weping Stone Isle"), levelOf(275, "Guild Hall Isle of Weping Stone")]).toEqual(Array(2).fill({ name: "Isle of Weeping Stone", level: null }));
  // The program calls the second level of this one the first
  expect(levelOf(567, "Cathedral of Flames Lvl 1")).toEqual({ name: "Cathedral of Flames", level: 2 });
});
