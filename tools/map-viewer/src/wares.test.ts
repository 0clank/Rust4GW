import { expect, test } from "vitest";
import { waresOf } from "./wares";
import type { Ware } from "./world";

const ware = (name: string | null, kind: number, more: Partial<Ware> = {}): Ware => ({ name, exactly: null, model: 7, kind, pieces: 1, price: null, ...more });

test("a trader shows what it costs, and for how many", () => {
  const [sells] = waresOf({ shop: "trader", wares: [ware("Iron Ingot", 11, { pieces: 10, price: [260, 260] }), ware("Ruby", 11, { price: [1300, 1450] })] });
  expect(sells!.rows).toEqual([
    { name: "Iron Ingot", price: "260 gold for 10" },
    { name: "Ruby", price: "1,300 to 1,450 gold" },
  ]);
});

test("what a collector wants is apart from what it gives", () => {
  const lists = waresOf({ shop: "collector", wares: [ware("Oni Talon", 30), ware("Bag", 3)] });
  expect(lists.map((list) => [list.title, list.rows.map((row) => row.name)])).toEqual([["Wants", ["Oni Talon"]], ["Gives", ["Bag"]]]);
});

test("runes of the same name are told apart", () => {
  const [sells] = waresOf({ shop: "trader", wares: [ware("Warrior Rune", 8, { exactly: "Minor Absorption" })] });
  expect(sells!.rows[0]!.name).toBe("Warrior Rune: Minor Absorption");
});

test("a ware without a name says what it is", () => {
  expect(waresOf({ shop: "crafter", wares: [ware(null, 27)] })[0]!.rows).toEqual([{ name: "Sword without a name (model 7)", price: "" }]);
});

test("somebody without wares has no list", () => {
  expect(waresOf({ shop: null, wares: [] })).toEqual([]);
});
