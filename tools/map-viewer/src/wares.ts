// What one gets from an NPC, in words.

import type { Npc, Ware, WikiNpc, WikiWare } from "./world";

/** For wares whose name the game has not told. */
// GWA2_ID_Items.au3: ID_TYPE_*
const KINDS: Record<number, string> = {
  2: "Axe", 3: "Bag", 4: "Boots", 5: "Bow", 7: "Chest armor", 8: "Upgrade", 10: "Dye", 11: "Material", 12: "Offhand", 13: "Gloves",
  15: "Hammer", 16: "Headgear", 18: "Key", 19: "Leggings", 22: "Wand", 24: "Shield", 26: "Staff", 27: "Sword", 29: "Kit",
  30: "Trophy", 31: "Scroll", 32: "Daggers", 35: "Scythe", 36: "Spear",
};
const TROPHY = 30;

export interface Row {
  name: string;
  price: string;
  /** What it takes besides gold, and what it is like */
  more?: string[];
}

export interface List {
  title: string;
  rows: Row[];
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

const TRADES = /merchant|collector|crafter|weaponsmith|armorer|artisan|trader|trainer/i;

/** Empty if one gets nothing from the NPC. */
export function waresOf(npc: Pick<Npc, "shop" | "wares" | "wiki">): List[] {
  const seen = recorded(npc);
  const { wiki } = npc;
  if (!wiki) return seen;
  const quests: List[] = wiki.quests.length > 0
    ? [{ title: "Quests", note: "", rows: wiki.quests.map(({ name, gives }) => ({ name, price: gives ? "starts here" : "" })) }]
    : [];
  // The wiki has no prices of traders, because they change
  if (npc.shop === "trader" || wiki.wares.length === 0) {
    const isUnknown = seen.length === 0 && wiki.services.some((service) => TRADES.test(service));
    return [...seen, ...(isUnknown ? [{ title: "Wares", rows: [], note: "Not recorded, and its page in the wiki does not list them." }] : []), ...quests];
  }
  // The dye is a "Vial of Dye" in the game, and a "Vial of Dye (Gray)" in the wiki
  const names = wiki.wares.flatMap(({ name, costs }) => [name, ...costs.map(({ item }) => item)]).map((name) => name.toLowerCase());
  const others = npc.wares.filter(({ name }) => name !== null && !names.some((known) => known === name.toLowerCase() || known.startsWith(`${name.toLowerCase()} (`)));
  return [
    ...fromWiki(wiki),
    ...(others.length > 0 ? [{ title: "Also in its shop", note: "Recorded, but not in the wiki.", rows: others.map(rowOf) }] : []),
    ...quests,
  ];
}

const written = (costs: WikiWare["costs"]) => costs.map(({ item, amount }) => `${amount} ${item}`).join(", ");

function fromWiki({ wares }: WikiNpc): List[] {
  const list = (title: string, note: string, ...kinds: WikiWare["kind"][]): List[] => {
    const some = wares.filter(({ kind }) => kinds.includes(kind));
    if (some.length === 0) return [];
    // Nearly all collectors want the same for each thing, so it is said once
    const price = written(some[0]!.costs);
    const isSame = kinds.includes("collector") && price !== "" && some.every(({ costs }) => written(costs) === price);
    const rows = some.map(({ name, details, gold, costs }): Row => ({
      name,
      price: gold === null ? "" : `${gold.toLocaleString("en")} gold`,
      more: [
        ...(isSame || costs.length === 0 ? [] : [`For ${written(costs)}`]),
        // Armor without a bonus has "None" there
        ...(details ? [details.split("; ").filter((part) => part !== "None").join("; ")] : []),
      ],
    }));
    const wants = some[0]!.costs.map(({ item, amount }) => ({ name: item, price: `${amount} for each` }));
    const isUnknown = some.every(({ gold, costs }) => gold === null && costs.length === 0);
    return [...(isSame ? [{ title: "Wants", note: "", rows: wants }] : []), { title, rows, note: isUnknown ? note : "" }];
  };
  return [
    ...list("Gives", "The wiki does not say what it wants.", "collector"),
    ...list("Sells", "", "sells"),
    ...list("Makes", "The wiki does not say what it takes.", "crafts", "armor"),
    ...list("Teaches", "", "skill"),
  ];
}

const rowOf = (ware: Ware): Row => ({ name: nameOf(ware), price: priceOf(ware) });

/** Empty if the NPC has no shop, or if nobody has seen its wares. */
function recorded(npc: Pick<Npc, "shop" | "wares">): List[] {
  const list = (title: string, wares: Ware[], note = ""): List[] =>
    wares.length > 0 ? [{ title, note, rows: wares.map(rowOf) }] : [];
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
