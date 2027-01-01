// Where the Zaishen quests lead, in our maps and foes. The names of the rotation are those of the wiki, and some of ours differ.

import { slugOf, type FoeOf, type Foes, type MapOf } from "../site/data";
import type { Zaishen } from "./rotation";

export interface PlaceOfQuest {
  where: string;
  /** Of a dungeon the first level. */
  map: MapOf | null;
  levels: number;
  targets: FoeOf[];
}

/** Maps that have another name in our database, by the names of the wiki. */
const OTHER_NAMES: Record<string, number> = {
  // https://wiki.guildwars.com/wiki/Genius_Operated_Living_Enchanted_Manifestation
  "G.O.L.E.M.": 664,
  "Ascalon Foothills": 103,
  "Tahnnakai Temple": 269,
  "The Floodplain of Mahnkelon": 384,
  "Plains of Jarin": 430,
  "Cliffs of Dohjok": 432,
  "Lahtenda Bog": 484,
};

/** The name in the wiki, which is the one in the game. Ours has a few typing errors. */
export const wikiNameOf = ({ id, name }: Pick<MapOf, "id" | "name">): string => Object.keys(OTHER_NAMES).find((it) => OTHER_NAMES[it] === id) ?? name;

/** Bounties whose name is not that of one foe, and those whose foe is in several places. Each is from the page of the quest in the wiki. */
const BOUNTIES: Record<string, { where: string; foes?: string[] }> = {
  "Vengeful Aatxe": { where: "The Underworld" },
  // https://wiki.guildwars.com/wiki/The_Four_Horsemen_(Zaishen_quest)
  "The Four Horsemen": { where: "The Underworld", foes: ["madruk-dhuum", "thul-za-dhuum", "ghozer-dhuum", "kazhad-dhuum"] },
  // https://wiki-en.guildwars.com/wiki/The_Darkness_(Zaishen_quest)
  "The Darknesses": { where: "The Hall of Heroes", foes: ["the-darkness-boss"] },
  // https://wiki.guildwars.com/wiki/The_Iron_Forgeman
  "The Iron Forgeman": { where: "Sorrow's Furnace", foes: [] },
  // https://wiki.guildwars.com/wiki/The_Stygian_Underlords_(Zaishen_quest)
  "The Stygian Underlords": { where: "Stygian Veil", foes: ["stygian-underlord"] },
  // https://wiki.guildwars.com/wiki/The_Stygian_Lords_(Zaishen_quest)
  "The Stygian Lords": { where: "Stygian Veil", foes: ["stygian-lord"] },
  // https://wiki.guildwars.com/wiki/Harn_and_Maxine_Coldstone_(Zaishen_quest)
  "Harn and Maxine Coldstone": { where: "Perdition Rock", foes: ["harn-coldstone", "maxine-coldstone"] },
  // https://wiki.guildwars.com/wiki/Verata_(Zaishen_quest)
  Verata: { where: "Kessex Peak", foes: ["verata-the-necromancer"] },
  // https://wiki.guildwars.com/wiki/Chung,_the_Attuned_(Zaishen_quest)
  "Chung, the Attuned": { where: "The Undercity" },
  // https://wiki.guildwars.com/wiki/Quansong_Spiritspeak_(Zaishen_quest): not the mission of the same name
  "Quansong Spiritspeak": { where: "Tahnnakai Temple" },
};

/** Where one goes with a party. Jaya Bluffs and Haiju Lagoon count as outposts in our list. */
const isArea = ({ what, foes }: MapOf) => what === null || what === "area" || (what === "outpost" && foes.hard > 0);

/** An area by its name, or the first level of a dungeon, and how many levels there are. */
export function areaCalled(maps: readonly MapOf[], name: string): Pick<PlaceOfQuest, "map" | "levels"> {
  const wanted = slugOf(name);
  const own = maps.find((it) => it.id === OTHER_NAMES[name]) ?? maps.find((it) => isArea(it) && slugOf(it.name) === wanted);
  if (own) return { map: own, levels: 1 };
  const levels = maps.filter((it) => it.name.startsWith(`${name}, level `));
  return { map: levels.find((it) => it.name.endsWith(" 1")) ?? null, levels: Math.max(1, levels.length) };
}

function placeOfBounty(name: string, maps: readonly MapOf[], { foes, places }: Pick<Foes, "foes" | "places">): PlaceOfQuest {
  const known = BOUNTIES[name];
  const slugs = known?.foes ?? [slugOf(name)];
  const targets = slugs.flatMap((slug) => foes.find((it) => it.slug === slug) ?? []);
  const [first] = targets;
  // The list of bosses knows the area where a mission has the same name
  const listed = known ? undefined : maps.find((it) => it.id === first?.about[0]?.map);
  if (listed) return { where: listed.name, map: listed, levels: 1, targets };
  const where = known?.where ?? places[first?.places[0] ?? -1]?.name ?? "";
  return { where, ...areaCalled(maps, where), targets };
}

export function placeOf(kind: Zaishen, name: string, maps: readonly MapOf[], foes: Pick<Foes, "foes" | "places">): PlaceOfQuest {
  if (kind === "bounty") return placeOfBounty(name, maps, foes);
  const mission = kind === "mission" ? maps.find((it) => it.what === "mission" && slugOf(it.name) === slugOf(name)) : undefined;
  return { where: name, ...(mission ? { map: mission, levels: 1 } : areaCalled(maps, name)), targets: [] };
}
