import { expect, test } from "vitest";
import { waresOf } from "./wares";
import type { Ware, WikiNpc, WikiWare } from "./world";

const ware = (name: string | null, kind: number, more: Partial<Ware> = {}): Ware => ({ name, exactly: null, model: 7, kind, pieces: 1, price: null, ...more });

test("a trader shows what it costs, and for how many", () => {
  const [sells] = waresOf({ wiki: null, shop: "trader", wares: [ware("Iron Ingot", 11, { pieces: 10, price: [260, 260] }), ware("Ruby", 11, { price: [1300, 1450] })] });
  expect(sells!.rows).toEqual([
    { name: "Iron Ingot", price: "260 gold for 10" },
    { name: "Ruby", price: "1,300 to 1,450 gold" },
  ]);
});

test("what a collector wants is apart from what it gives", () => {
  const lists = waresOf({ wiki: null, shop: "collector", wares: [ware("Oni Talon", 30), ware("Bag", 3)] });
  expect(lists.map((list) => [list.title, list.rows.map((row) => row.name)])).toEqual([["Wants", ["Oni Talon"]], ["Gives", ["Bag"]]]);
});

test("runes of the same name are told apart", () => {
  const [sells] = waresOf({ wiki: null, shop: "trader", wares: [ware("Warrior Rune", 8, { exactly: "Minor Absorption" })] });
  expect(sells!.rows[0]!.name).toBe("Warrior Rune: Minor Absorption");
});

test("a ware without a name says what it is", () => {
  expect(waresOf({ wiki: null, shop: "crafter", wares: [ware(null, 27)] })[0]!.rows).toEqual([{ name: "Sword without a name (model 7)", price: "" }]);
});

test("somebody without wares has no list", () => {
  expect(waresOf({ wiki: null, shop: null, wares: [] })).toEqual([]);
});

const page = (wares: WikiWare[], more: Partial<WikiNpc> = {}): WikiNpc => ({ services: [], wares, quests: [], source: "", ...more });
const listed = (kind: WikiWare["kind"], name: string, more: Partial<WikiWare> = {}): WikiWare => ({ kind, name, details: null, gold: null, costs: [], ...more });
const hides = [{ item: "Naga Hide", amount: 3 }];

test("what a collector wants for everything is said once", () => {
  const wiki = page([
    listed("collector", "Gloves", { details: "Assassin; armor 25; None", costs: hides }),
    listed("collector", "Gauntlets", { details: "Warrior; armor 35", costs: hides }),
  ]);
  expect(waresOf({ shop: null, wares: [], wiki })).toEqual([
    { title: "Wants", note: "", rows: [{ name: "Naga Hide", price: "3 for each" }] },
    { title: "Gives", note: "", rows: [
      { name: "Gloves", price: "", more: ["Assassin; armor 25"] },
      { name: "Gauntlets", price: "", more: ["Warrior; armor 35"] },
    ] },
  ]);
});

test("a collector who wants different things says so for each", () => {
  const wiki = page([listed("collector", "Gloves", { costs: hides }), listed("collector", "Bag", { costs: [{ item: "Oni Talon", amount: 5 }] })]);
  const lists = waresOf({ shop: "collector", wares: [], wiki });
  expect(lists.map((list) => [list.title, list.rows.map((row) => row.more)])).toEqual([["Gives", [["For 3 Naga Hide"], ["For 5 Oni Talon"]]]]);
});

test("a crafter takes gold and materials", () => {
  const wiki = page([listed("crafts", "Cleaver", { gold: 1500, costs: [{ item: "Iron Ingot", amount: 4 }, { item: "Wood Plank", amount: 1 }] })]);
  expect(waresOf({ shop: "crafter", wares: [], wiki })[0]!.rows).toEqual([
    { name: "Cleaver", price: "1,500 gold", more: ["For 4 Iron Ingot, 1 Wood Plank"] },
  ]);
});

test("a trader keeps its recorded prices", () => {
  const wiki = page([listed("sells", "Ruby")]);
  expect(waresOf({ shop: "trader", wares: [ware("Ruby", 11, { price: [1300, 1300] })], wiki })[0]!.rows).toEqual([{ name: "Ruby", price: "1,300 gold" }]);
});

test("recorded wares that the wiki does not have are not lost, and the others are not shown twice", () => {
  const wiki = page([listed("sells", "Vial of Dye (Gray)"), listed("sells", "Bag")]);
  const lists = waresOf({ shop: "merchant", wares: [ware("Vial of Dye", 10), ware("Bag", 3), ware("Hunter Mask", 16)], wiki });
  expect(lists.map((list) => [list.title, list.rows.map((row) => row.name)])).toEqual([
    ["Sells", ["Vial of Dye (Gray)", "Bag"]],
    ["Also in its shop", ["Hunter Mask"]],
  ]);
});

test("a shop that nobody knows says so, and quests are shown", () => {
  const wiki = page([], { services: ["weaponsmith"], quests: [{ name: "The Search", gives: true }, { name: "The Find", gives: false }] });
  const [wares, quests] = waresOf({ shop: null, wares: [], wiki });
  expect(wares!.note).toMatch(/Not recorded/);
  expect(quests!.rows).toEqual([{ name: "The Search", price: "starts here" }, { name: "The Find", price: "" }]);
});
