// What one farms with a route, for the categories of the list. Those of our bots are below, and whoever shares a way says it in the route planner.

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

/**
 * By the names of the routes, the main thing first. It is from what each bot says about itself. Gifts for Nicholas are those for which his page
 * has the farm. The seven vanquishes with a fixed way take the blessings for a title, and for the ones of the Kurzicks and the Luxons
 * https://wiki.guildwars.com/wiki/Allegiance_rank names vanquishes as the way to get them.
 */
export const OF_OURS: Readonly<Record<string, readonly Farmed[]>> = {
  // Kurzicks
  ferndale: ["titles"],
  "drazach-thicket": ["titles"],
  // Luxons
  "mount-qinkai": ["titles"],
  "silent-surf": ["titles"],
  // Asura, Norn and Ebon Vanguard
  "magus-stones": ["titles"],
  "varajar-fells": ["titles"],
  "dalada-uplands": ["titles"],
  deldrimor: ["titles"],
  ldoa: ["titles"],
  lightbringer: ["titles"],
  "lightbringer-sunspear": ["titles"],

  brightclaw: ["weapons"],
  "focus-of-hanaku": ["weapons"],
  froggy: ["weapons"],
  "jade-brotherhood": ["weapons", "nicholas"],
  kappa: ["weapons", "nicholas"],
  kournans: ["weapons", "nicholas"],
  // For weapons of Purity: https://wiki.guildwars.com/wiki/Ministerial_Commendation
  "ministerial-commendations": ["weapons"],
  "ministerial-commendations-assassin": ["weapons"],
  "shards-of-orr": ["weapons"],
  voltaic: ["weapons"],
  "vsf-perma-tank": ["weapons"],
  wingstorm: ["weapons"],
  zodiac: ["weapons"],

  "glints-challenge": ["armor"],
  "nexus-challenge": ["armor"],
  "sunspear-armor": ["armor"],

  "fissure-of-woe": ["rare"],
  "fow-tower-of-courage": ["rare"],
  "gemstone-margonite": ["rare", "titles"],
  "gemstone-stygian": ["rare", "titles"],
  "gemstone-torment": ["rare", "titles"],
  gemstones: ["rare"],
  underworld: ["rare"],
  "underworld-pantheon": ["rare"],
  "underworld-plains-trainer": ["rare"],
  "uw-chamber-traps": ["rare"],

  "cathedral-of-flames": ["materials"],
  "dragon-moss": ["materials", "nicholas"],
  feathers: ["materials"],
  "feathers-assassin": ["materials"],
  "feathers-assassin-fast": ["materials"],
  mantids: ["materials", "weapons"],
  skrees: ["materials", "nicholas"],
  "spirit-slaves": ["materials"],
  "spirit-slaves-assassin": ["materials"],

  "drake-flesh": ["nicholas"],
  "eden-iris": ["nicholas"],
  minotaurs: ["nicholas", "materials"],
  "missing-daughter": ["nicholas"],
  "outcast-halcyon": ["nicholas"],
  "siege-golems": ["nicholas"],
  "skale-fins": ["nicholas"],
  "varajar-berserkers": ["nicholas"],

  "elite-tomes": ["tomes"],
  "elite-tomes-ranger": ["tomes"],
  "elite-tomes-monk": ["tomes"],
  "elite-tomes-necromancer": ["tomes"],
  "elite-tomes-mesmer": ["tomes"],
  "elite-tomes-elementalist": ["tomes"],
  "elite-tomes-assassin": ["tomes"],
  "elite-tomes-ritualist": ["tomes"],
  "elite-tomes-paragon": ["tomes"],
  "elite-tomes-dervish": ["tomes"],

  "barbarous-shore": ["chests"],
  "barbarous-shore-whole-map": ["chests"],
  boreal: ["chests"],
  "bukdek-byway": ["chests"],
  "nf-q8-chests": ["chests", "weapons"],
  pongmei: ["chests"],
  "pongmei-assassin": ["chests"],
  "rheas-crater-chests": ["chests"],
  tasca: ["chests"],

  "am-fah-600-spirit-bond": ["loot", "nicholas"],
  corsairs: ["loot", "nicholas"],
  kilroy: ["loot"],
  raptors: ["loot", "titles", "nicholas"],
  "tunnels-of-the-forsaken": ["loot"],
  "tunnels-of-the-forsaken-small-team": ["loot"],
  vaettirs: ["loot", "titles"],
  "wajjun-bazaar": ["loot"],
  "war-supply-keiran": ["loot", "titles"],
  warden: ["loot"],
};

/** Nothing for a route that nobody has put into a category yet. */
export const farmedBy = (id: string): readonly Farmed[] => (Object.hasOwn(OF_OURS, id) ? OF_OURS[id]! : []);
