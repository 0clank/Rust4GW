import { resolve } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase } from "../server/database";
import { outlineOf } from "../server/outline";
import type { Files } from "../src/site/data";

let all: Files;
beforeAll(async () => {
  all = await readDatabase(resolve(import.meta.dirname, "../../.."));
}, 60_000);

const map = (slug: string) => all.maps.maps.find((it) => it.slug === slug)!;
const foe = (slug: string) => all.foes.foes.find((it) => it.slug === slug)!;

test("nothing has the address of another one", () => {
  const lists = { maps: all.maps.maps, foes: all.foes.foes, items: all.items.items, npcs: all.npcs.npcs, pets: all.pets.pets };
  for (const [name, list] of Object.entries(lists)) {
    const slugs = list.map((it) => it.slug);
    expect(slugs.length - new Set(slugs).size, name).toBe(0);
    expect(slugs.filter((it) => !/^[a-z0-9-]+$/.test(it)), name).toEqual([]);
  }
});

// https://wiki.guildwars.com/wiki/Am_Fah_Marksman and https://wiki.guildwars.com/wiki/Plague_Idol
test("a foe has its loot, its elite skill and its places", () => {
  const marksman = foe("am-fah-marksman");
  expect(marksman).toMatchObject({ name: "Am Fah Marksman", profession: "ranger", creature: "Human", levels: [[20, 26]] });
  expect(marksman.drops.map(([item]) => item)).toContain("Plague Idol");
  const elites = marksman.skills.map(([at]) => all.foes.skills[at]!).filter((it) => it.elite);
  expect(elites.map((it) => it.name)).toContain("Spike Trap");
  const here = marksman.spots.filter(([id, hard]) => id === map("wajjun-bazaar").id && hard === 1);
  expect(here.length).toBeGreaterThan(20);
});

test("an item says who takes it, and they say what they give", () => {
  const idol = all.items.items.find((it) => it.slug === "plague-idol")!;
  expect(idol.taken.map(([npc]) => npc).sort()).toEqual(["kegai", "kiishen", "magistrate-raisung", "ohtah"]);
  const kegai = all.npcs.npcs.find((it) => it.slug === "kegai")!;
  expect(kegai.kind).toBe("collector");
  expect(kegai.wares.every((it) => it.costs.some(([item, amount]) => item === "Plague Idol" && amount === 5))).toBe(true);
  expect(kegai.spots.map(([id]) => id)).toContain(map("wajjun-bazaar").id);
});

test("everything that a list names is there", () => {
  const items = new Set(all.items.items.map((it) => it.name));
  const missing = all.foes.foes.flatMap((it) => it.drops.map(([item]) => item)).filter((it) => !items.has(it));
  expect(missing).toEqual([]);
  const npcs = new Set(all.npcs.npcs.map((it) => it.slug));
  expect(all.items.items.flatMap((it) => it.taken).filter(([npc]) => !npcs.has(npc))).toEqual([]);
  const maps = new Set(all.maps.maps.map((it) => it.id));
  const used = [...all.foes.foes.flatMap((it) => it.spots), ...all.pets.pets.flatMap((it) => it.spots), ...all.npcs.npcs.flatMap((it) => it.spots)];
  expect(used.filter(([id]) => !maps.has(id))).toEqual([]);
});

test("the ground of a map gets one line around it, and one around each hole", () => {
  const piece = (left: number, bottom: number, right: number, top: number) => ({
    left, right, top, bottom, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right, plane: 0, links: [],
  });
  // A ring of four pieces
  const ring = [piece(0, 0, 3000, 1000), piece(0, 2000, 3000, 3000), piece(0, 1000, 1000, 2000), piece(2000, 1000, 3000, 2000)];
  const outline = outlineOf(ring as never)!;
  expect([outline.west, outline.south, outline.east, outline.north]).toEqual([0, 0, 3000, 3000]);
  expect(outline.path.match(/M/g)).toHaveLength(2);
  expect(outlineOf([])).toBeNull();
});
