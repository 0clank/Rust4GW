// Several maps can have the same name, such as a mission and the area it is in. These are the words that tell them apart.

import type { OutpostKind } from "./outposts";

/** A mission outpost is one whose mission has another number, or is not in the lists of the wiki. */
export type What = "area" | "mission" | "mission outpost" | "town" | "outpost";

const SUFFIX = / (Explorable|Mission|Default)$/;

/** What the program calls maps that have another name in the wiki. */
const CALLED: Readonly<Record<string, string>> = {
  "Assault The Stronghold": "Assault on the Stronghold",
  "Snowmen Lair": "Secret Lair of the Snowmen",
  "Warbands of Brothers": "Warband of Brothers",
};
/** The program has no names for these. */
const UNNAMED: ReadonlyMap<number, string> = new Map([[880, "Tunnels of the Forsaken Lvl 1"], [881, "Tunnels of the Forsaken Lvl 2"], [882, "Tunnels of the Forsaken Lvl 3"]]);

/** The name of a map as the wiki has it, as far as this tells it, and which level of a dungeon it is. */
export function levelOf(id: number, name: string): { name: string; level: number | null } {
  const [, own = "", level] = /^(.*?)(?: Lvl (\d+))?$/.exec(UNNAMED.get(id) ?? name) ?? [];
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

const RANK = ["area", "mission", "town", "mission outpost", "outpost", null];

/** By name, and of the same name first those with foes, and then the areas. */
export const inOrder = (a: MapEntry, b: MapEntry) =>
  a.name.localeCompare(b.name) || Number(b.foes > 0) - Number(a.foes > 0) || RANK.indexOf(a.what) - RANK.indexOf(b.what) || a.id - b.id;

/** The maps on the same ground that have recorded foes, if this one has none. */
export function foesElsewhere(id: number, all: readonly MapEntry[]): MapEntry[] {
  const map = all.find((one) => one.id === id);
  if (!map || map.foes > 0 || map.landscape === null) return [];
  return all.filter((one) => one.landscape === map.landscape && one.foes > 0).sort(inOrder);
}
