// What a shop has, in words.

import type { Npc, Ware } from "./world";

/** For wares whose name the game has not told. */
// GWA2_ID_Items.au3: ID_TYPE_*
const KINDS: Record<number, string> = {
  2: "Axe", 3: "Bag", 4: "Boots", 5: "Bow", 7: "Chest armor", 8: "Upgrade", 10: "Dye", 11: "Material", 12: "Offhand", 13: "Gloves",
  15: "Hammer", 16: "Headgear", 18: "Key", 19: "Leggings", 22: "Wand", 24: "Shield", 26: "Staff", 27: "Sword", 29: "Kit",
  30: "Trophy", 31: "Scroll", 32: "Daggers", 35: "Scythe", 36: "Spear",
};
const TROPHY = 30;

export interface List {
  title: string;
  rows: { name: string; price: string }[];
  /** What the numbers mean, or why there are none */
  note: string;
}

function nameOf({ name, exactly, kind, model }: Ware): string {
  const known = name ?? `${KINDS[kind] ?? "Item"} without a name (model ${model})`;
  return exactly ? `${known}: ${exactly}` : known;
}

function priceOf({ price, pieces }: Ware): string {
  if (!price) return "";
  const [least, most] = price.map((gold) => gold.toLocaleString("en"));
  return `${least}${least === most ? "" : ` to ${most}`} gold${pieces > 1 ? ` for ${pieces}` : ""}`;
}

/** Empty if the NPC has no shop, or if nobody has seen its wares. */
export function waresOf(npc: Pick<Npc, "shop" | "wares">): List[] {
  const list = (title: string, wares: Ware[], note = ""): List[] =>
    wares.length > 0 ? [{ title, note, rows: wares.map((ware) => ({ name: nameOf(ware), price: priceOf(ware) })) }] : [];
  switch (npc.shop) {
    case "trader": return list("Sells", npc.wares, "Prices when it was recorded. They change with what players buy and sell.");
    case "collector":
      return [
        ...list("Wants", npc.wares.filter((ware) => ware.kind === TROPHY)),
        ...list("Gives", npc.wares.filter((ware) => ware.kind !== TROPHY), "How many it wants is not recorded."),
      ];
    case "crafter":
    case "weaponsmith": return list("Makes", npc.wares, "The materials and gold it takes are not recorded.");
    default: return list("Sells", npc.wares);
  }
}
