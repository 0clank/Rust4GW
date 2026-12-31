// Several maps can have the same name, such as a mission and the area it is in. These are the words that tell them apart.

import type { OutpostKind } from "./outposts";

/** A mission outpost is one whose mission has another number, or is not in the lists of the wiki. */
export type What = "area" | "mission" | "mission outpost" | "town" | "outpost" | "guild hall" | "arena";

const SUFFIX = / (Explorable|Mission|Default)$/;

/** What the program calls maps that have another name in the wiki. */
const CALLED: Readonly<Record<string, string>> = {
  "Assault The Stronghold": "Assault on the Stronghold",
  "Snowmen Lair": "Secret Lair of the Snowmen",
  "Warbands of Brothers": "Warband of Brothers",
};
const byNumber = (names: Readonly<Record<string, readonly number[]>>): ReadonlyMap<number, string> => new Map(Object.entries(names).flatMap(([name, ids]) => ids.map((id) => [id, name] as const)));

/** Each has a number for its outpost, for a battle and for a visit. */
const GUILD_HALLS = byNumber({
  "Warrior's Isle": [4, 7, 171],
  "Hunter's Isle": [5, 8, 172],
  "Wizard's Isle": [6, 9, 173],
  "Burning Isle": [52, 67, 167],
  "Frozen Isle": [68, 170, 176],
  "Nomad's Isle": [69, 174, 177],
  "Druid's Isle": [70, 168, 178],
  "Isle of the Dead": [71, 175, 179],
  "Isle of Weeping Stone": [275, 355, 361],
  "Isle of Jade": [276, 356, 362],
  "Imperial Isle": [357, 359, 363],
  "Isle of Meditation": [358, 360, 364],
  "Uncharted Isle": [529, 531, 533],
  "Isle of Wurms": [530, 532, 534],
  "Corrupted Isle": [537, 539, 541],
  "Isle of Solitude": [538, 540, 542],
});

/** Players fight each other there. Many have a number for each kind of battle. */
const ARENAS = byNumber({
  "D'Alessio Arena": [65, 318, 339, 823],
  "Fort Koga": [180, 320, 341, 826],
  "Amnoon Arena": [182, 319, 340, 824],
  "Heroes' Crypt": [208, 321, 342, 828],
  "The Crag": [184, 832],
  "Churranu Island Arena": [504, 825],
  "Ahmtur Arena": [535],
  "Shiverpeak Arena": [314, 322, 343, 836],
  "Shing Jea Arena": [366, 834],
  "Ascalon Arena": [308, 835],
  "Sunspear Arena": [536, 833],
  "Dragon Arena": [368, 786],
  "The Hall of Heroes": [75, 344, 600],
  "The Courtyard": [78, 345],
  "Burial Mounds": [80],
  "The Underworld (guild battle)": [84, 185, 186, 187, 347],
  "Fetid River": [593],
  Antechamber: [598],
  Annihilation: [309, 311],
  "Kill Count Training": [310],
  "Obelisk Annihilation Training": [312],
  "Fort Aspenwood": [221],
  "The Jade Quarry": [223],
  "Saltspray Beach": [299, 328, 329],
  "Etnaran Keys": [300, 335, 336],
  "Grenz Frontier": [228, 331, 332],
  "The Ancestral Lands": [229, 333, 334],
  "Kaanai Canyon": [231, 337, 338],
  "Rollerbeetle Racing": [467],
  "Kilroy's Punchout Tournament": [726],
  "The Norn Fighting Tournament": [700],
});

/** Of these the program has no name, or not that of the game. */
const OTHERS = byNumber({
  "Tunnels of the Forsaken Lvl 1": [880],
  "Tunnels of the Forsaken Lvl 2": [881],
  "Tunnels of the Forsaken Lvl 3": [882],
  "Forsaken Tunnels Lvl 1": [780],
  "Forsaken Tunnels Lvl 2": [877],
  "Forsaken Tunnels Lvl 3": [878],
  // It does not count the first level of these
  "Cathedral of Flames Lvl 1": [560],
  "Cathedral of Flames Lvl 2": [567],
  "Cathedral of Flames Lvl 3": [568],
  "Catacombs of Kathandrax Lvl 3": [676],
  "Slavers Exile Lvl 1": [577],
  "Slavers Exile Lvl 2": [620],
  "Slavers Exile Lvl 3": [621],
  "Slavers Exile Lvl 4": [622],
  "Slavers Exile Lvl 5": [623],
  "Battledepths Lvl 1": [625],
  "The Underworld": [461],
  "Bad Tide Rising": [422],
  "A Chance Encounter": [861],
  "Isle of the Nameless (PvP)": [784],
  "Lion's Arch Keep": [840, 844],
  "Divinity Coast (War in Kryta)": [839],
  "D'Alessio Seaboard (War in Kryta)": [841],
  "Riverside Province (War in Kryta)": [843],
  Rise: [846],
  "Beetletun (War in Kryta)": [850],
  "Aurora Glade (War in Kryta)": [851],
  "Majesty's Rest (War in Kryta)": [852],
  "Watchtower Coast (War in Kryta)": [853],
  "What Waits in Shadow": [860],
  "Tracking the Corruption": [862],
  "Cantha Courier Crisis": [863],
  "A Treaty's a Treaty": [864],
  "Deadly Cargo": [865],
  "The Rescue Attempt": [866],
  "Violence in the Streets": [867],
  "Calling All Thugs": [869],
  "Finding Jinnai": [870],
  "Raid on Shing Jea Monastery": [871],
  "Raid on Kaineng Center": [872],
  "Ministry of Oppression": [873],
  "The Rise of the White Mantle": [773],
  "Haiju Lagoon (quest)": [506],
  "Jaya Bluffs (quest)": [507],
  "Tsumei Village (quest)": [509, 511],
  "Minister Cho's Estate (quest)": [512],
  "Varajar Fells (quest)": [708],
  "Beknur Harbor": [457],
  "Lion's Arch (Sunspears in Kryta)": [385],
  "Kaineng Center (Sunspears in Cantha)": [400],
  "Lion's Arch (Halloween)": [808],
  "Lion's Arch (Wintersday)": [809],
  "Lion's Arch (Canthan New Year)": [810],
  "Ascalon City (Wintersday)": [811],
  "Droknar's Forge (Halloween)": [812],
  "Droknar's Forge (Wintersday)": [813],
  "Kaineng Center (Canthan New Year)": [817],
  "Kamadan, Jewel of Istan (Halloween)": [818],
  "Kamadan, Jewel of Istan (Wintersday)": [819],
  "Kamadan, Jewel of Istan (Canthan New Year)": [820],
  "Eye of the North (Wintersday)": [821],
});

/** Towns during a festival, and where one waits for a battle. The list of the outposts does not have them. */
const TOWNS: ReadonlySet<number> = new Set([189, 385, 400, 549, 808, 809, 810, 811, 812, 813, 817, 818, 819, 820, 821]);

/** What a map is that has nothing to do with the areas and missions of its name. */
export const whatForPlayers = (id: number): "guild hall" | "arena" | "town" | null => (GUILD_HALLS.has(id) ? "guild hall" : ARENAS.has(id) ? "arena" : TOWNS.has(id) ? "town" : null);

/** The name of a map as the wiki has it, as far as this tells it, and which level of a dungeon it is. */
export function levelOf(id: number, name: string): { name: string; level: number | null } {
  const [, own = "", level] = /^(.*?)(?: Lvl (\d+))?$/.exec(GUILD_HALLS.get(id) ?? ARENAS.get(id) ?? OTHERS.get(id) ?? name) ?? [];
  return { name: CALLED[own] ?? own, level: level === undefined ? null : Number(level) };
}

/** Quests and dungeons that are only in Eye of the North. The wiki has no region for most of the quests. */
// GWA2_ID_Maps.au3: from ID_HALL_OF_MONUMENTS to ID_EPILOGUE
export const isOfTheNorth = (id: number) => id >= 646 && id <= 710;

/** Without what the program adds to tell maps apart. */
export const shortName = (name: string) => name.replace(SUFFIX, "");

/**
 * What a map is that is no town or outpost, or only the outpost of a mission. `name` as the program has it, `others` those of
 * the maps that are called the same without the additions, and `areas` what areas with this name are for the wiki. Null: nothing says it, and no other map has the name.
 */
export function whatOf(name: string, others: readonly string[], areas: ReadonlySet<string>): What | null {
  if (name.endsWith(" Explorable")) return "area";
  if (name.endsWith(" Mission")) return "mission";
  // The outpost of a mission has the same number, so this one is both
  if (others.some((other) => other.endsWith(" Explorable"))) return "mission";
  if (others.some((other) => other.endsWith(" Mission"))) return "outpost";
  if (areas.has("Explorable area")) return "area";
  return areas.has("Mission") ? "mission" : null;
}

/** The same for a town or an outpost, of which the list of them says the kind. */
export function whatOutpost(kind: OutpostKind, others: readonly string[], areas: ReadonlySet<string>): What {
  if (kind !== "mission") return kind;
  const isElsewhere = others.some((other) => other.endsWith(" Mission"));
  return areas.has("Mission") && !isElsewhere ? "mission" : "mission outpost";
}

export interface MapEntry {
  id: number;
  /** Without additions. `what` tells maps with the same name apart */
  name: string;
  what: What | null;
  /** How many are recorded */
  foes: number;
  hasGround: boolean;
  /** Its ground as a file of the game. Several maps can have the same */
  landscape: number | null;
}

/** What it is and what is recorded, such as `area, 111 foes`. */
const factsOf = ({ what, foes }: MapEntry): string[] => [...(what ? [what] : []), ...(foes > 0 ? [`${foes} foe${foes === 1 ? "" : "s"}`] : [])];

/** Such as `Nahpui Quarter (265), area, 111 foes`. */
export const titleOfMap = (map: MapEntry): string => [`${map.name} (${map.id})`, ...factsOf(map)].join(", ");

/** The same without its name. */
export const aboutMap = (map: MapEntry): string => [...factsOf(map), String(map.id)].join(", ");

const RANK = ["area", "mission", "town", "mission outpost", "outpost", "guild hall", "arena", null];

/** By name, and of the same name first those with foes, and then the areas. */
export const inOrder = (a: MapEntry, b: MapEntry) =>
  a.name.localeCompare(b.name) || Number(b.foes > 0) - Number(a.foes > 0) || RANK.indexOf(a.what) - RANK.indexOf(b.what) || a.id - b.id;

/** The maps on the same ground that have recorded foes, if this one has none. */
export function foesElsewhere(id: number, all: readonly MapEntry[]): MapEntry[] {
  const map = all.find((one) => one.id === id);
  if (!map || map.foes > 0 || map.landscape === null) return [];
  return all.filter((one) => one.landscape === map.landscape && one.foes > 0).sort(inOrder);
}
