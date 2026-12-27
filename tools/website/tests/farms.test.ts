import { expect, test } from "vitest";
import { droppersOf, farmsOf, itemsOn, rowsOf } from "../src/farm-finder/farms";
import type { FoeOf, MapOf, RunOf } from "../src/site/data";

const map = (id: number, name: string) => ({ id, name, slug: name.toLowerCase() }) as MapOf;
const maps = new Map([map(1, "Bazaar"), map(2, "Tunnels"), map(3, "Crater")].map((it) => [it.id, it]));
const run = (map: number, seconds: number, more: Partial<RunOf> = {}): RunOf => ({ map, seconds, party: 8, killed: 100, coins: 0, items: {}, ...more });
const foe = (name: string, drops: string[], spots: FoeOf["spots"]) => ({ slug: name, name, drops: drops.map((it) => [it]), spots }) as unknown as FoeOf;

test("a farm is the average of its runs, and its numbers are for an hour", () => {
  // One run without any gold: that counts too
  const farms = farmsOf([run(1, 1_000, { items: { gold: 3 }, coins: 500 }), run(1, 2_000, { items: { white: 4 }, killed: 200 }), run(2, 1_800, { items: { gold: 1 } })], maps);
  expect(farms[0]).toMatchObject({ runs: 2, seconds: 1_500, killed: 150, coins: 250, items: { gold: 1.5, white: 2, blue: 0 } });
  const rows = rowsOf(farms, maps, "gold", null);
  // 1.5 in 25 minutes, and 1 in 30
  expect(rows.map((it) => [it.map.name, it.gold])).toEqual([["Bazaar", 3.6], ["Tunnels", 2]]);
  // 150 foes in 25 minutes are more than 100 in 30
  expect(rows.map((it) => it.foes)).toEqual([360, 200]);
});

test("for one item only maps with foes that drop it count, also those that nobody has recorded as a whole", () => {
  const foes = [
    foe("thief", ["Idol", "Cloth"], [[1, 1, 26, 0, 0], [1, 1, 26, 1, 1], [3, 1, 26, 0, 0], [2, 0, 20, 0, 0]]),
    foe("healer", ["Idol"], [[3, 1, 26, 0, 0], [3, 1, 26, 1, 1]]),
    foe("wolf", ["Fur"], [[2, 1, 5, 0, 0]]),
  ];
  const droppers = droppersOf({ name: "Idol" }, { foes });
  // The thief of the Tunnels only stands there in normal mode
  expect([...droppers]).toEqual([[1, 2], [3, 3]]);
  const rows = rowsOf(farmsOf([run(1, 1_800), run(2, 1_800)], maps), maps, "item", droppers);
  expect(rows.map((it) => [it.map.name, it.droppers, it.item])).toEqual([["Bazaar", 2, 4], ["Crater", 3, null]]);
  expect(itemsOn(3, { foes })).toEqual([["Idol", 3], ["Cloth", 1]]);
});
