import { expect, test } from "vitest";
import { capturesOf } from "../src/database/captures";
import { ATTRIBUTES, fightsLike, foeRows, gotOf, isFor, isWantedFoe, isWantedItem, isWantedNpc, itemRows, namesOf, npcRows, onMaps, type WantedFoe, type WantedItem, type WantedNpc } from "../src/database/model";
import { armorOf, healthOf } from "../src/database/strength";
import { detailsOf, several, some } from "../src/database/words";
import type { FoeOf, Foes, ItemOf, MapOf, NpcOf, PetOf, Ware } from "../src/site/data";

const map = (id: number, name: string, region: string, campaign = "Factions"): MapOf => ({
  id, name, region, campaign, slug: name.toLowerCase(), what: "area", continent: "cantha", foes: { normal: 0, hard: 0 }, hasGround: true, at: [0, 0],
});
const maps = new Map([map(1, "Bazaar", "Kaineng City"), map(2, "Tunnels", "Kaineng City"), map(3, "Forest", "Echovald Forest"), map(4, "Coast", "Istan", "Nightfall")].map((it) => [it.id, it]));

const foe = (name: string, more: Partial<FoeOf> = {}): FoeOf => ({
  slug: name.toLowerCase(), name, profession: null, secondary: null, creature: null, boss: false, fleshy: null, levels: [], skills: [], places: [], drops: [], spots: [],
  about: [], armies: [], armor: [], armorLevel: null, weak: [], resists: [], ranks: { normal: [], hard: [] }, health: [], note: null, picture: null, source: "", ...more,
});
const files = (foes: FoeOf[]): Foes => ({
  foes,
  levels: [],
  places: [{ name: "Forest", map: 3, region: "Echovald Forest", campaign: "Factions" }],
  skills: [
    { name: "Spike Trap", profession: "ranger", elite: true, type: "trap", isForPlayers: true },
    { name: "Monster Bite", profession: null, elite: true, type: "skill", isForPlayers: false },
  ],
});
const anyPlace = { campaign: null, region: null, map: null };
const anyFoe: WantedFoe = { ...anyPlace, text: "", isBoss: false, profession: null, creature: null, levels: null, drops: null, isRecorded: false, skill: null };

test("places are counted for the chosen mode only", () => {
  const thief = foe("Thief", { spots: [[1, 1, 26, 0, 0], [1, 1, 26, 5, 5], [2, 1, 26, 0, 0], [2, 0, 20, 0, 0]] });
  const [hard] = foeRows(files([thief]), maps, "hard");
  const [normal] = foeRows(files([thief]), maps, "normal");
  expect(hard!.on.map((it) => [it.map.name, it.count])).toEqual([["Bazaar", 2], ["Tunnels", 1]]);
  expect(normal!.spots).toBe(1);
  // Without the wiki, the level is the one from the recording
  expect([hard!.levels, normal!.levels]).toEqual([[26], [20]]);
});

test("maps that the page does not know are left out", () => {
  expect(onMaps(maps, [99, 1])).toEqual([{ map: maps.get(1), count: 1 }]);
});

test("a foe is found by its map in the wiki as well as by a recording", () => {
  const data = files([foe("Seen", { spots: [[4, 1, 20, 0, 0]] }), foe("Named", { places: [0] }), foe("Lost")]);
  const rows = foeRows(data, maps, "hard");
  const found = (wanted: Partial<WantedFoe>) => rows.filter((it) => isWantedFoe(it, { ...anyFoe, ...wanted }, new Map(), data.skills, data.places)).map((it) => it.foe.name);
  expect(found({ campaign: "Nightfall" })).toEqual(["Seen"]);
  expect(found({ region: "Echovald Forest" })).toEqual(["Named"]);
  expect(found({ map: 3 })).toEqual(["Named"]);
  expect(found({ isRecorded: true })).toEqual(["Seen"]);
  expect(found({ text: "forest" })).toEqual(["Named"]);
  expect(found({})).toEqual(["Seen", "Named", "Lost"]);
});

test("a foe of several levels fits if one of them does", () => {
  const data = files([foe("Oni", { levels: [[20, 25], [24, 30]] })]);
  const fits = (levels: [number, number], mode: "normal" | "hard") => isWantedFoe(foeRows(data, maps, mode)[0]!, { ...anyFoe, levels }, new Map(), data.skills, data.places);
  expect(fits([28, 30], "hard")).toBe(true);
  expect(fits([28, 30], "normal")).toBe(false);
  expect(fits([26, 29], "hard")).toBe(false);
});

const item = (name: string, more: Partial<ItemOf> = {}): ItemOf => ({ slug: name.toLowerCase(), name, kind: null, foes: 0, taken: [], source: "", ...more });
const anyItem: WantedItem = { ...anyPlace, text: "", kind: null, creature: null, profession: null, gets: null, fromBoss: false, isRecorded: false };

test("the best map for an item has the most foes of all kinds that drop it", () => {
  const foes = [
    foe("Thief", { drops: [["Idol"]], spots: [[1, 1, 26, 0, 0], [1, 1, 26, 1, 1], [2, 1, 26, 0, 0]] }),
    foe("Boss", { boss: true, drops: [["Idol"], ["Sword"]], spots: [[2, 1, 28, 0, 0], [2, 0, 28, 0, 0]] }),
    foe("Healer", { drops: [["Idol"]], spots: [[2, 1, 26, 0, 0]] }),
  ];
  const rows = itemRows([item("Idol"), item("Sword", { kind: "unique" })], foeRows(files(foes), maps, "hard"), maps, "hard");
  expect(rows[0]!.on.map((it) => [it.map.name, it.count])).toEqual([["Tunnels", 3], ["Bazaar", 2]]);
  expect(rows[0]!.from.map((it) => it.row.foe.name)).toEqual(["Thief", "Boss", "Healer"]);
  const found = (wanted: Partial<WantedItem>) => rows.filter((it) => isWantedItem(it, { ...anyItem, ...wanted }, () => [])).map((it) => it.item.name);
  expect(found({ text: "healer" })).toEqual(["Idol"]);
  expect(found({ kind: "unique" })).toEqual(["Sword"]);
  expect(found({ map: 1 })).toEqual(["Idol"]);
});

// The words are from the database, as the wiki has them
test("what a collector gives is known by its details", () => {
  const got = (name: string, details: string | null) => gotOf({ name, details });
  expect(got("Wailing Wand", "Cold damage: 11-22; needs 9 Curses")).toBe("weapon");
  // Staves have energy too
  expect(got("Channeling Staff", "Energy +10 Lightning Dmg: 11-22; needs 9 Channeling Magic")).toBe("weapon");
  expect(got("Jeweled Chakram", "Energy +12; needs 9 Illusion Magic")).toBe("focus");
  expect(got("Exalted Aegis", "Armor: 16; needs 9 Strength; Health +30")).toBe("shield");
  expect(got("Shing Jea Boots", "Warrior; armor 20; Armor +5 (vs. physical)")).toBe("armor");
  expect(got("Salvage Kit", "Uses remaining: 25")).toBe("other");
  expect(got("Bag", null)).toBe("other");
});

const ware = (name: string, details: string | null, more: Partial<Ware> = {}): Ware => ({ kind: "collector", name, details, gold: null, costs: [], ...more });
const npc = (name: string, more: Partial<NpcOf> = {}): NpcOf => ({ slug: name.toLowerCase(), name, kind: "others", services: [], profession: null, places: [], spots: [], wares: [], quests: [], picture: null, source: null, ...more });
const anyNpc: WantedNpc = { ...anyPlace, text: "", kind: null, givesQuests: false, takes: null, gives: null, profession: null, isRecorded: false };

test("a filter for a class goes by what the thing needs", () => {
  expect(isFor(ware("Wailing Wand", "Cold damage: 11-22; needs 9 Curses; Energy +5"), "necromancer", ATTRIBUTES)).toBe(true);
  expect(isFor(ware("Wailing Wand", "Cold damage: 11-22; needs 9 Curses; Energy +5"), "monk", ATTRIBUTES)).toBe(false);
  expect(isFor(ware("Warrior Tyrian armor", null), "warrior", ATTRIBUTES)).toBe(true);
});

test("weapon and class have to fit the same thing", () => {
  const rows = npcRows(
    [
      npc("Kegai", { kind: "collector", wares: [ware("Wand", "Cold damage: 11-22; needs 9 Curses", { costs: [["Idol", 5]] }), ware("Ankh", "Energy +12; needs 9 Healing Prayers")] }),
      npc("Guard", { quests: [["Help", true]] }),
    ],
    [],
    maps,
  );
  const found = (wanted: Partial<WantedNpc>) => rows.filter((it) => isWantedNpc(it, { ...anyNpc, ...wanted }, ATTRIBUTES)).map((it) => it.npc.name);
  expect(found({ gives: "weapon", profession: "necromancer" })).toEqual(["Kegai"]);
  // There is something for monks, but it is no weapon
  expect(found({ gives: "weapon", profession: "monk" })).toEqual([]);
  expect(found({ kind: "trade" })).toEqual(["Kegai"]);
  expect(found({ takes: "Idol" })).toEqual(["Kegai"]);
  expect(found({ givesQuests: true })).toEqual(["Guard"]);
  expect(rows[0]!.takes).toEqual(["Idol", 5]);
});

test("pets with another speed do not fight the same", () => {
  const pet = { damage: "slashing", damageIfDire: null, attackTime: 2, fasterMove: 25, fourthAttack: null } as PetOf;
  expect(fightsLike(pet, { ...pet, name: "Lion" })).toBe(true);
  expect(fightsLike(pet, { ...pet, attackTime: 1.5 })).toBe(false);
});

test("a boss is taken where it is the surest", () => {
  const about = (map: number, more: object = {}) => ({ map, x: 1, y: 2, hardOnly: false, seldom: false, when: [], ...more });
  const [row] = foeRows(
    files([foe("Boss", { boss: true, skills: [[0]], about: [about(1, { seldom: true }), about(1, { when: ["during A Quest"] }), about(2, { when: ["not during A Mission"] }), about(3, { hardOnly: true })] })]),
    maps,
    "normal",
  );
  const when = (isHard: boolean) => capturesOf(row!, maps, isHard).map((it) => [it.map.id, it.when, it.words]);
  expect(when(false)).toEqual([[1, "quests", "during A Quest"], [2, "always", "not during A Mission"]]);
  expect(when(true)).toHaveLength(3);
});

const levels = [{ level: 20, health: 480, moreInHardMode: 0, armor: 60 }, { level: 26, health: 600, moreInHardMode: 120, armor: 78 }];

test("the armor of the wiki is for normal mode, and grows until level 20", () => {
  // Decision 349: 3 more for each level, up to level 20
  const low = foe("Bandit", { levels: [[14, 23]], armor: [["all", 42]] });
  expect(armorOf(low, "normal", levels).all).toEqual([["Armor", 42]]);
  expect(armorOf(low, "hard", levels).all).toEqual([["Armor", 60]]);
  const high = foe("Marksman", { levels: [[20, 26]], armor: [["blunt", 70], ["piercing", 70], ["slashing", 70], ["fire", 100], ["cold", 90]] });
  expect(armorOf(high, "hard", levels).all).toEqual([["Armor against weapons", 70], ["Armor against fire", 100], ["Armor against cold", 90]]);
  expect(armorOf(foe("Unknown", { levels: [[20, 26]] }), "hard", levels)).toEqual({ all: [["Armor", 60]], isGuess: true });
});

test("health is the recorded one, and a boss without a recording has none", () => {
  const marksman = foe("Marksman", { levels: [[20, 26]], health: [[26, 700]] });
  expect(healthOf(marksman, "hard", levels)).toEqual({ health: 700, isGuess: false });
  expect(healthOf(marksman, "normal", levels)).toEqual({ health: 480, isGuess: true });
  expect(healthOf(foe("Other", { levels: [[20, 26]] }), "hard", levels)).toEqual({ health: 720, isGuess: true });
  expect(healthOf(foe("Boss", { levels: [[20, 26]], boss: true }), "hard", levels)).toBe(null);
});

test("words for several things", () => {
  expect(several(5, "Plague Idol")).toBe("5 Plague Idols");
  expect(several(1, "Plague Idol")).toBe("1 Plague Idol");
  expect(several(10, "Pile of Glittering Dust")).toBe("10 Piles of Glittering Dust");
  expect(several(3, "Copper Ruby")).toBe("3 Copper Rubies");
  expect(several(2, "Amulet of the Mists")).toBe("2 Amulets of the Mists");
  expect(some(["A", "B", "C", "D"], 2)).toBe("A, B and 2 more");
  expect(namesOf(["Bukdek Byway", "Bukdek Byway (Winds of Change)", "Kaineng (Winds of Change)"])).toEqual(["Bukdek Byway", "Kaineng (Winds of Change)"]);
  expect(detailsOf({ details: "Energy +12; needs 9 Illusion Magic; Illusion Magic +1 (20% chance while using skills) Health +30" })).toEqual({
    needs: "needs 9 Illusion Magic",
    lines: ["Energy +12", "Illusion Magic +1 (20% chance while using skills)", "Health +30"],
  });
});
