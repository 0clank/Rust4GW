// What the user puts together: a player, up to seven heroes, and what they have used. This is also what is saved, shared and exported.

export const PIECES = ["head", "chest", "hands", "legs", "feet"] as const;
export type Piece = (typeof PIECES)[number];

export const SLOTS = 8;
export const MOST_HEROES = 7;
export const MOST_POINTS = 12;
/** At level 20 with both quests for attribute points: https://guildwars.fandom.com/wiki/Attribute_Point */
export const ALL_POINTS = 200;
/** What all ranks up to this one cost: https://wiki.guildwars.com/wiki/Attribute_point */
export const COST = [0, 1, 3, 6, 10, 15, 21, 28, 37, 48, 61, 77, 97];

/** A weapon, a shield or a focus. Upgrades are named by their `mod`. */
export interface Held {
  weapon: string;
  /** What it needs. For wands, staves, focus items and shields it can be one of several. */
  attribute: string | null;
  needs: number;
  prefix: string | null;
  suffix: string | null;
  inscription: string | null;
  /** Of old and unique items: a second one instead of an inscription. */
  inherent: string | null;
  customised: boolean;
}

export interface Member {
  /** `null` for the player. */
  hero: number | null;
  name: string;
  profession: string;
  secondary: string | null;
  /** Eight, 0 for an empty place. */
  skills: number[];
  /** Ranks without runes, only those above 0. */
  points: Record<string, number>;
  /** The attribute that the headgear of the player gives one more rank in. */
  headgear: string | null;
  armor: Record<Piece, { insignia: string | null; rune: string | null }>;
  main: Held | null;
  off: Held | null;
}

export interface Team {
  name: string;
  /** What to try with it, or why it fails. Of the examples, and for own notes. */
  notes: string;
  /** The player first. */
  members: Member[];
  /** By the numbers of their effects. */
  consumables: number[];
  blessings: Side[];
  /** Summoning stones, by the names of the items. */
  stones: string[];
  /** Ranks of titles that skills go by. */
  titles: Record<string, number>;
  map: number;
}

export type Side = "kurzick" | "luxon";

export const TITLES: Record<string, number> = {
  // What the simulation takes for recorded players: simulate.rs, `rank_of_title`
  "Allegiance rank": 4,
  "Asura rank": 5,
  "Deldrimor rank": 5,
  "Ebon Vanguard rank": 5,
  "Lightbringer rank": 5,
  "Norn rank": 1,
  "Sunspear rank": 5,
};
/** https://wiki.guildwars.com/wiki/Title */
export const MOST_OF_TITLE: Record<string, number> = {
  "Allegiance rank": 12,
  "Asura rank": 10,
  "Deldrimor rank": 10,
  "Ebon Vanguard rank": 10,
  "Lightbringer rank": 8,
  "Norn rank": 10,
  "Sunspear rank": 10,
};

export function noArmor(): Member["armor"] {
  const piece = () => ({ insignia: null, rune: null });
  return { head: piece(), chest: piece(), hands: piece(), legs: piece(), feet: piece() };
}

export function newMember(hero: number | null, name: string, profession: string): Member {
  return {
    hero,
    name,
    profession,
    secondary: null,
    skills: Array<number>(SLOTS).fill(0),
    points: {},
    headgear: null,
    armor: noArmor(),
    main: null,
    off: null,
  };
}

export function newTeam(): Team {
  return {
    name: "New team",
    notes: "",
    members: [newMember(null, "You", "ritualist")],
    consumables: [],
    blessings: [],
    stones: [],
    titles: { ...TITLES },
    map: 196,
  };
}

export const costOf = (rank: number) => COST[Math.min(Math.max(rank, 0), MOST_POINTS)]!;

export const pointsUsed = (member: Member) =>
  Object.values(member.points).reduce((sum, rank) => sum + costOf(rank), 0);

type Unknown = Record<string, unknown>;
const isObject = (value: unknown): value is Unknown => typeof value === "object" && value !== null && !Array.isArray(value);
const text = (value: unknown, otherwise: string) => (typeof value === "string" ? value.slice(0, 2_000) : otherwise);
const name = (value: unknown) => (typeof value === "string" && value !== "" ? value : null);
const whole = (value: unknown, least: number, most: number, otherwise: number) =>
  Number.isInteger(value) ? Math.min(Math.max(value as number, least), most) : otherwise;
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

function readRanks(value: unknown, most: (name: string) => number): Record<string, number> {
  if (!isObject(value)) return {};
  const ranks = Object.entries(value).map(([name, rank]) => [name, whole(rank, 0, most(name), 0)] as const);
  return Object.fromEntries(ranks.filter(([, rank]) => rank > 0));
}

function readHeld(value: unknown): Held | null {
  if (!isObject(value) || typeof value.weapon !== "string") return null;
  return {
    weapon: value.weapon,
    attribute: name(value.attribute),
    needs: whole(value.needs, 0, 13, 9),
    prefix: name(value.prefix),
    suffix: name(value.suffix),
    inscription: name(value.inscription),
    inherent: name(value.inherent),
    customised: value.customised !== false,
  };
}

function readMember(value: unknown): Member | null {
  if (!isObject(value) || typeof value.profession !== "string") return null;
  const hero = Number.isInteger(value.hero) ? (value.hero as number) : null;
  const armor = noArmor();
  const worn = isObject(value.armor) ? value.armor : {};
  for (const piece of PIECES) {
    const own = worn[piece];
    if (isObject(own)) armor[piece] = { insignia: name(own.insignia), rune: name(own.rune) };
  }
  const skills = list(value.skills);
  return {
    hero,
    name: text(value.name, hero === null ? "You" : "Hero"),
    profession: value.profession,
    secondary: name(value.secondary),
    skills: Array.from({ length: SLOTS }, (_, slot) => whole(skills[slot], 0, 100_000, 0)),
    points: readRanks(value.points, () => MOST_POINTS),
    headgear: name(value.headgear),
    armor,
    main: readHeld(value.main),
    off: readHeld(value.off),
  };
}

/** Reads a team that was saved, shared or written by hand. What is not known is left out, and `null` means that it is no team. */
export function readTeam(value: unknown): Team | null {
  if (!isObject(value)) return null;
  const members = list(value.members).map(readMember).filter((it) => it !== null);
  const player = members.find((it) => it.hero === null);
  if (!player) return null;
  const heroes = members.filter((it, at) => it.hero !== null && members.findIndex((other) => other.hero === it.hero) === at);
  return {
    name: text(value.name, "Team"),
    notes: text(value.notes, ""),
    members: [player, ...heroes.slice(0, MOST_HEROES)],
    consumables: list(value.consumables).filter((it) => Number.isInteger(it)) as number[],
    blessings: list(value.blessings).filter((it) => it === "kurzick" || it === "luxon"),
    stones: list(value.stones).filter((it) => typeof it === "string"),
    titles: { ...TITLES, ...readRanks(value.titles, (name) => MOST_OF_TITLE[name] ?? 0) },
    map: whole(value.map, 1, 10_000, 196),
  };
}
