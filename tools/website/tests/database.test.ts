import { readdirSync } from "node:fs";
import { resolve } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase, withWorld } from "../server/database";
import { outlineOf, walkedOn } from "../server/outline";
import type { Piece } from "../src/map-viewer/ground";
import { recordedOf } from "../src/map-viewer/heat";
import { distance } from "../src/map-viewer/portal";
import { slugOf, type Files } from "../src/site/data";
import { game } from "./facts";

const home = resolve(import.meta.dirname, "../../..");
let all: Files;
beforeAll(async () => {
  all = await readDatabase(home);
}, 60_000);

const map = (slug: string) => all.maps.maps.find((it) => it.slug === slug)!;
const quest = (slug: string) => all.quests.quests.find((it) => it.slug === slug)!;
const foe = (slug: string) => all.foes.foes.find((it) => it.slug === slug)!;

test("nothing has the address of another one", () => {
  const lists = { maps: all.maps.maps, foes: all.foes.foes, items: all.items.items, npcs: all.npcs.npcs, pets: all.pets.pets, quests: all.quests.quests };
  for (const [name, list] of Object.entries(lists)) {
    const slugs = list.map((it) => it.slug);
    expect(slugs.length - new Set(slugs).size, name).toBe(0);
    expect(slugs.filter((it) => !/^[a-z0-9-]+$/.test(it)), name).toEqual([]);
  }
});

// https://wiki.guildwars.com/wiki/Am_Fah_Marksman and https://wiki.guildwars.com/wiki/Plague_Idol
test("the skills have the numbers that teams are written with", () => {
  const byId = new Map(all.start.skills.map(([id, name]) => [id, name]));
  const different = game.facts.skills.filter((it) => byId.get(it.id) !== it.name).map((it) => it.name);
  expect(different).toEqual([]);
});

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

// https://wiki.guildwars.com/wiki/Track_Down_Panaku and https://wiki.guildwars.com/wiki/The_Great_Northern_Wall
test("a quest says who gives it, what to do, what one gets and what comes next", () => {
  expect(quest("track-down-panaku")).toMatchObject({
    kind: "main", campaign: "Factions", story: { chapter: "Shing Jea Island" }, classes: ["assassin"], before: ["Opening Strike"], after: ["Dual Strike"],
    steps: ["Seek out Panaku in Kinya Province."], rewards: [["Experience", 600], ["Gold", 50]], npcs: [["jinzo", true], ["panaku", false]], place: null,
  });
  const jinzo = all.npcs.npcs.find((it) => it.slug === "jinzo")!;
  expect(jinzo.quests).toContainEqual(["Track Down Panaku", true, "track-down-panaku"]);
  const wall = quest("the-great-northern-wall");
  expect(all.quests.places[wall.place!]).toMatchObject({ map: map("the-great-northern-wall").id, region: "Ascalon" });
});

test("a mission is not on the area with its name", () => {
  // 219 is the mission Boreas Seabed, and 247 the area
  expect(all.quests.places[quest("boreas-seabed").place!]!.map).toBe(219);
  // The same with 225 and 233, but our list calls 225 "Raisu Palace (outpost)"
  expect(all.quests.places[quest("raisu-palace").place!]!.map).toBe(225);
});

test("quests are written without the marks of the wiki, and each reward always in the same way", () => {
  const { quests } = all.quests;
  const words = quests.flatMap((it) => [...it.steps, ...it.needs.map(({ text }) => text), ...it.rewards.map(([what]) => what)]);
  expect(words.filter((it) => /\[ ?(?:sic|\d|s\])|\]\]| \.(?: |$)/.test(it))).toEqual([]);
  const rewards = new Set(quests.flatMap((it) => it.rewards.map(([what]) => what)));
  expect([...rewards].filter((it) => /^(?:gold|xp|experience)\b/i.test(it)).sort()).toEqual(["Experience", "Gold", "Gold Zaishen Coin"]);
  expect(rewards.size - new Set([...rewards].map((it) => it.toLowerCase())).size).toBe(0);
});

test("only a few of the quests that others name have no page", () => {
  const pages = new Set(all.quests.quests.map((it) => it.slug));
  const missing = all.quests.quests.flatMap((it) => [...it.before, ...it.after]).filter((it) => !pages.has(slugOf(it)));
  expect(missing.filter((it) => it.startsWith("Talk:"))).toEqual([]);
  expect(new Set(missing).size).toBeLessThan(12);
});

test("everything that a list names is there", () => {
  const items = new Set(all.items.items.map((it) => it.name));
  const missing = all.foes.foes.flatMap((it) => it.drops.map(([item]) => item)).filter((it) => !items.has(it));
  expect(missing).toEqual([]);
  const npcs = new Set(all.npcs.npcs.map((it) => it.slug));
  expect(all.items.items.flatMap((it) => it.taken).filter(([npc]) => !npcs.has(npc))).toEqual([]);
  expect(all.quests.quests.flatMap((it) => it.npcs).filter(([npc]) => !npcs.has(npc))).toEqual([]);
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

test("the ground on which only our bots walk is found, but not what is behind an exit", () => {
  const piece = (left: number, right: number) => ({ top: 1000, bottom: 0, topLeft: left, topRight: right, bottomLeft: left, bottomRight: right, plane: 0, links: [] });
  // An outpost, and the mission with the same number on ground of its own, in two pieces
  const pieces = new Map([[1, piece(0, 3000)], [2, piece(5000, 9000)], [3, piece(9000, 12_000)], [4, piece(20_000, 24_000)]]);
  const map = { pieces, links: [[2, 3]], exits: [], beyond: new Set([2, 3, 4]) } as never;
  expect(walkedOn(map, [[[5500, 500], [8000, 500]]])).toEqual([pieces.get(2), pieces.get(3)]);
  // Only 600 of it are beside the outpost
  expect(walkedOn(map, [[[1000, 500], [2500, 500]], [[5000, 500], [5600, 500]]])).toEqual([]);
});

test("the ground of a mission is the one that it is played on, and its outpost keeps its own", async () => {
  const isOn = (pieces: Iterable<Piece>, x: number, y: number) => [...pieces].some((it) => y > it.bottom && y < it.top && distance(it, { x, y }) === 0);
  await withWorld(home, async (_, world) => {
    // bots/missions/nightfall/gate_of_pain.json: Jarindok in the outpost, and the first place of the mission
    const [mission, outpost, area] = [await world.load(494), await world.outpostOf(494), await world.outpostOf(470)];
    expect([isOn(mission.pieces.values(), 26_156, -7_688), isOn(mission.pieces.values(), -15_068, 3_333)]).toEqual([true, false]);
    expect([isOn(outpost!.pieces.values(), 26_156, -7_688), isOn(outpost!.pieces.values(), -15_068, 3_333)]).toEqual([false, true]);
    // The Domain of Pain is no mission
    expect(area).toBeNull();
  });
  expect(all.maps.maps.find((it) => it.id === 494)).toMatchObject({ name: "Gate of Pain", what: "mission", hasGround: true });
});

test("the land under a mission that is played on platforms above it is out of reach", async () => {
  await withWorld(home, async (_, world) => {
    const { pieces, beyond } = await world.load(435);
    const inside = [...pieces].filter(([place]) => !beyond.has(place)).map(([, piece]) => piece);
    const isOn = (x: number, y: number) => inside.some((it) => y > it.bottom && y < it.top && distance(it, { x, y }) === 0);
    // bots/missions/nightfall/grand_court_of_sebelkeh.json: the middle and the three rifts
    expect([isOn(1446, 2837), isOn(1430, -441), isOn(3560, 4874), isOn(-844, 4870)]).toEqual([true, true, true, true]);
    // The platforms are 9,000 long at most. The land goes on for 60,000
    const wide = Math.max(...inside.map((it) => it.topRight)) - Math.min(...inside.map((it) => it.topLeft));
    expect(wide).toBeLessThan(9000);
  });
});

test("a place with several numbers is listed once, and each level of a dungeon by itself", () => {
  const called = (name: string) => all.maps.maps.filter((it) => it.name.startsWith(name)).map((it) => it.id);
  // 314, 322, 343 and 836 are the battles there
  expect(called("Shiverpeak Arena")).toEqual([181]);
  // GWCA counts them the same way: the hall in the middle, and four places behind it. Of two, the ground is not known
  expect(called("Slavers' Exile")).toEqual([577, 620, 621]);
});

test("each file with simulated heat belongs to a map", () => {
  const slugs = new Set(all.maps.maps.map((it) => it.slug));
  const files = readdirSync(resolve(home, "tools/website/src/measured/heat")).map((it) => it.replace(".json", ""));
  expect(files.filter((it) => !slugs.has(it))).toEqual([]);
});

test("the spots of recorded runs are read, and a database from before it had them has none", async () => {
  await withWorld(home, async (db, world) => {
    // Wajjun Bazaar was recorded 13 times in hard mode by the end of 2026
    const spots = world.recordedSpots(239);
    // All kinds that the database knows are on some heatmap
    const { normal, hard } = recordedOf(spots);
    expect(hard.fights!.runs).toBeGreaterThan(5);
    expect(hard.deaths!.runs).toBeGreaterThanOrEqual(13);
    const shown = [normal, hard].flatMap((it) => [it.deaths, it.fights, it.loot]).reduce((sum, it) => sum + (it?.spots.length ?? 0), 0);
    expect(shown).toBe(spots.length);
    db.run("DROP TABLE seen_spot");
    expect(world.recordedSpots(239)).toEqual([]);
  });
});
