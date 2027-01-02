// What one farms with a route, for the categories of the list. The files of our bots say it as `gives`, and whoever shares a way says it in the route
// planner. The window of the bot has the same categories: crates/gw-json/src/format.rs

/** In the order of the list. `of` is for the middle of a sentence. */
export const FARMED = {
  titles: { name: "Titles", of: "titles" },
  weapons: { name: "Weapons", of: "weapons" },
  armor: { name: "Hero armor", of: "hero armor" },
  rare: { name: "Ectos, shards and gems", of: "ectos, shards and gems" },
  materials: { name: "Materials", of: "materials" },
  nicholas: { name: "Gifts for Nicholas", of: "gifts for Nicholas" },
  tomes: { name: "Elite tomes", of: "elite tomes" },
  chests: { name: "Chests", of: "chests" },
  loot: { name: "Gold and loot", of: "gold and loot" },
} as const;
export type Farmed = keyof typeof FARMED;
export const ALL_FARMED = Object.keys(FARMED) as Farmed[];

export const isFarmed = (value: unknown): value is Farmed => typeof value === "string" && Object.hasOwn(FARMED, value);

/** "titles", "weapons and chests" or "weapons, materials and gifts for Nicholas" */
export function farmedInWords(all: readonly Farmed[]): string {
  const words = all.map((it) => FARMED[it].of);
  return words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}
