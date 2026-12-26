// What the user puts together: a player, up to seven heroes, and what they have used. This is also what is saved, shared and exported.

import type { Basics, Side } from "./facts";

export const PIECES = ["head", "chest", "hands", "legs", "feet"] as const;
export type Piece = (typeof PIECES)[number];

export const SLOTS = 8;
export const MOST_HEROES = 7;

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

/** The highest rank of each title that nobody has chosen a rank for. */
function readTitles({ titles }: Basics, value: unknown): Team["titles"] {
  const chosen = isObject(value) ? value : {};
  return Object.fromEntries(titles.map(({ name, highest }) => [name, whole(chosen[name], 0, highest, highest)]));
}

export function newTeam(basics: Basics): Team {
  return {
    name: "New team",
    notes: "",
    members: [newMember(null, "You", "ritualist")],
    consumables: [],
    blessings: [],
    stones: [],
    titles: readTitles(basics, null),
    map: 196,
  };
}

type Unknown = Record<string, unknown>;
const isObject = (value: unknown): value is Unknown => typeof value === "object" && value !== null && !Array.isArray(value);
const text = (value: unknown, otherwise: string) => (typeof value === "string" ? value.slice(0, 2_000) : otherwise);
const name = (value: unknown) => (typeof value === "string" && value !== "" ? value : null);
const whole = (value: unknown, least: number, most: number, otherwise: number) =>
  Number.isInteger(value) ? Math.min(Math.max(value as number, least), most) : otherwise;
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

function readPoints(value: unknown, most: number): Record<string, number> {
  if (!isObject(value)) return {};
  const ranks = Object.entries(value).map(([name, rank]) => [name, whole(rank, 0, most, 0)] as const);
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

function readMember(basics: Basics, value: unknown): Member | null {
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
    points: readPoints(value.points, basics.costs.length - 1),
    headgear: name(value.headgear),
    armor,
    main: readHeld(value.main),
    off: readHeld(value.off),
  };
}

/** Reads a team that was saved, shared or written by hand. What is not known is left out, and `null` means that it is no team. */
export function readTeam(basics: Basics, value: unknown): Team | null {
  if (!isObject(value)) return null;
  const members = list(value.members).map((it) => readMember(basics, it)).filter((it) => it !== null);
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
    titles: readTitles(basics, value.titles),
    map: whole(value.map, 1, 10_000, 196),
  };
}
