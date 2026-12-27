import { expect, test } from "vitest";
import { firstShown, placesOfFoe, placesOfPet, whoDrops } from "../src/places/sought";
import type { FoeOf, MapOf, PetOf, PlaceOf } from "../src/site/data";

const map = (id: number, name: string, continent = "cantha"): MapOf => ({
  id, name, continent, slug: name.toLowerCase(), region: null, campaign: null, what: "area", foes: { normal: 0, hard: 0 }, hasGround: true, at: [0, 0],
});
const maps = new Map([map(1, "Bazaar"), map(2, "Tunnels"), map(3, "Crater")].map((it) => [it.id, it]));
const place = (name: string, id: number | null): PlaceOf => ({ name, map: id, region: null, campaign: null });
const places = [place("Bazaar", 1), place("Crater", 3), place("Undercity", null), place("Undercity (Winds of Change)", null)];
const foe = (name: string, more: Partial<FoeOf>): FoeOf =>
  ({ slug: name.toLowerCase(), name, boss: false, places: [], drops: [["Idol"]], spots: [], about: [], levels: [], ...more }) as FoeOf;

test("the map viewer shows who drops an item in the chosen mode, and which maps only the wiki names", () => {
  const foes = [
    foe("Sun", { boss: true, spots: [[1, 1, 28, 5, 5], [1, 1, 28, 6, 6], [1, 1, 28, 7, 7]] }),
    foe("Healer", { spots: [[2, 1, 26, 0, 0]] }),
    foe("Thief", { spots: [[1, 1, 26, 0, 0], [2, 1, 26, 0, 0], [2, 0, 20, 0, 0]], places: [0, 1, 2, 3] }),
    foe("Wolf", { drops: [], spots: [[1, 1, 5, 0, 0]] }),
  ];
  const hard = whoDrops({ name: "Idol" }, { foes, places }, maps, "hard");
  // The boss has the most places, but is the last and white
  expect(hard.kinds.map((it) => it.name)).toEqual(["Thief", "Healer", "Sun"]);
  expect(hard.kinds[2]).toMatchObject({ color: "#ffffff", isNamed: true });
  expect(new Set(hard.kinds.map((it) => it.color)).size).toBe(3);
  expect(hard.on.map((it) => [it.map.name, it.count])).toEqual([["Bazaar", 4], ["Tunnels", 2]]);
  expect(hard.named.map((it) => it.name)).toEqual(["Crater"]);
  expect(hard.others).toEqual(["Undercity"]);
  expect(whoDrops({ name: "Idol" }, { foes, places }, maps, "normal").on.map((it) => it.map.name)).toEqual(["Tunnels"]);
});

test("a place from the list of bosses is only shown where nobody recorded the boss", () => {
  const about = (id: number, more: object = {}) => ({ map: id, x: 1, y: 1, hardOnly: false, seldom: false, when: [], ...more });
  const boss = foe("Boss", { boss: true, spots: [[1, 1, 28, 0, 0]], about: [about(1), about(2), about(3, { hardOnly: true })] });
  const shown = (mode: "normal" | "hard") => placesOfFoe(boss, { places }, maps, mode).kinds.map((it) => [it.key, it.spots.map((spot) => spot.map)]);
  expect(shown("hard")).toEqual([["seen", [1]], ["about", [2, 3]]]);
  // In normal mode there is no recording, so the list is all there is
  expect(shown("normal")).toEqual([["about", [1, 2]]]);
});

test("older pets have a color of their own", () => {
  const tiger = { name: "Tiger", places: [[0, 5], [1, 15]], spots: [[1, 5, 0, 0], [3, 15, 0, 0]] } as unknown as PetOf;
  expect(placesOfPet(tiger, { places }, maps).kinds.map((it) => [it.key, it.spots.length])).toEqual([["usual", 1], ["older", 1]]);
});

test("the map to begin with", () => {
  const sought = placesOfFoe(foe("Thief", { spots: [[1, 1, 26, 0, 0], [2, 1, 26, 0, 0], [2, 1, 26, 1, 1]] }), { places }, maps, "hard");
  expect(firstShown(sought, "crater", "bazaar", false)).toBe("crater");
  expect(firstShown(sought, null, "bazaar", false)).toBe("bazaar");
  // It is not on the map of the bar
  expect(firstShown(sought, null, "crater", false)).toBe("tunnels");
  expect(firstShown(sought, null, null, true)).toBe("cantha");
  expect(firstShown({ kinds: [], on: [], named: [], others: [] }, null, "bazaar", true)).toBe(null);
});
