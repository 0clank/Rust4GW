// One search for everything: maps, foes, elite skills, items, pets, NPCs and quests.

import type { Found, FoundKind } from "./data";
import { linkTo } from "./now";
import type { ToolKey } from "./pages";

/** The name of each kind, and the tool that shows it. */
export const KINDS: Record<FoundKind, { name: string; one: string; tool: ToolKey }> = {
  map: { name: "Maps", one: "map", tool: "map-viewer" },
  foe: { name: "Foes", one: "foe", tool: "foes" },
  elite: { name: "Elite skills", one: "elite skill", tool: "foes" },
  item: { name: "Items", one: "item", tool: "items" },
  pet: { name: "Pets", one: "pet", tool: "pets" },
  npc: { name: "NPCs", one: "NPC", tool: "npcs" },
  quest: { name: "Quests", one: "quest", tool: "quests" },
};
const shown = Object.values(KINDS);

const or = new Intl.ListFormat("en-GB", { type: "disjunction" });
const and = new Intl.ListFormat("en-GB");
/** "Search a map, foe or item" */
export const HINT = `Search a ${or.format(shown.map((it) => it.one))}`;
/** "Maps, Foes and Items" */
export const ALL_KINDS = and.format(shown.map((it, at) => (at === 0 || it.name === "NPCs" ? it.name : it.name.toLowerCase())));

/** Where a click on it leads. */
export function addressOf([kind, slug]: Found): string {
  switch (kind) {
    case "map": return linkTo("map-viewer", null, { map: slug });
    case "foe": return linkTo("foes", slug);
    case "elite": return linkTo("foes", null, { elite: "all", skill: slug });
    case "item": return linkTo("items", slug);
    case "pet": return linkTo("pets", slug);
    case "npc": return linkTo("npcs", slug);
    case "quest": return linkTo("quests", slug);
  }
}

const plain = (text: string) => text.normalize("NFD").replace(/[\u0300-\u036f'"]/g, "").toLowerCase();

/** 0 is the best: the whole name, its beginning, the beginning of a word, and anywhere in it. */
function far(name: string, wanted: string): number | null {
  if (name === wanted) return 0;
  if (name.startsWith(wanted)) return 1;
  if (name.includes(` ${wanted}`)) return 2;
  return name.includes(wanted) ? 3 : null;
}

const order = Object.keys(KINDS) as FoundKind[];

/** The best ones first, and of those as good as each other maps before foes and so on. */
export function find(all: readonly Found[], text: string, most: number): Found[] {
  const wanted = plain(text).trim();
  if (wanted.length < 2) return [];
  return all
    .flatMap((it) => {
      const away = far(plain(it[2]), wanted);
      return away === null ? [] : [{ it, away }];
    })
    .sort((a, b) => a.away - b.away || order.indexOf(a.it[0]) - order.indexOf(b.it[0]) || a.it[2].length - b.it[2].length || a.it[2].localeCompare(b.it[2]))
    .slice(0, most)
    .map(({ it }) => it);
}
