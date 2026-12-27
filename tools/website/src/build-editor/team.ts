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

/** By the names of the animal and of what it has become. */
export interface Pet {
  kind: string;
  evolution: string;
}

/** Most kinds are like a wolf, and elder ones are in the middle. The simulation gives such a one to whoever has none chosen. */
export const USUAL_PET: Pet = { kind: "Wolf", evolution: "Elder" };

/** What the player can take another weapon set for: gw-engine, tactics/swaps.rs. Links go by the order. */
export const USES = ["spells", "enchantments", "low_energy", "danger", "out_of_reach"] as const;
export type Use = (typeof USES)[number];

/** A weapon set besides the first one. */
export interface OtherSet {
  main: Held | null;
  off: Held | null;
  uses: Use[];
  /** Those of the bar that it is for as well. */
  skills: number[];
}

/** The game has four: https://wiki.guildwars.com/wiki/Weapon_set */
export const MOST_SETS = 4;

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
  /** From the second set on. Only of the player. */
  otherSets: OtherSet[];
  /** It only counts with a skill for pets on the bar. */
  pet: Pet;
}

/** The member with this weapon set in the hands, 0 for the first one. */
export function withSet(member: Member, at: number): Member {
  const set = member.otherSets[at - 1];
  return set ? { ...member, main: set.main, off: set.off } : member;
}

export const MODES = ["normal", "hard"] as const;
export type Mode = (typeof MODES)[number];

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
  /** What the simulation plays: a map or a mission. */
  map: number;
  /** The name of the farm on this map whose bot plays. `null` for the usual one, which kills all foes or plays the mission. */
  farm: string | null;
  mode: Mode;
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
    otherSets: [],
    pet: USUAL_PET,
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
    farm: null,
    mode: "hard",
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

function readSet(value: unknown): OtherSet | null {
  if (!isObject(value)) return null;
  const uses = list(value.uses);
  const skills = list(value.skills).filter((it) => Number.isInteger(it)) as number[];
  return {
    main: readHeld(value.main),
    off: readHeld(value.off),
    uses: USES.filter((it) => uses.includes(it)),
    skills: [...new Set(skills)].slice(0, SLOTS),
  };
}

export function readMember(basics: Basics, value: unknown): Member | null {
  if (!isObject(value) || typeof value.profession !== "string") return null;
  const hero = Number.isInteger(value.hero) ? (value.hero as number) : null;
  const armor = noArmor();
  const worn = isObject(value.armor) ? value.armor : {};
  for (const piece of PIECES) {
    const own = worn[piece];
    if (isObject(own)) armor[piece] = { insignia: name(own.insignia), rune: name(own.rune) };
  }
  const skills = list(value.skills);
  const others = hero === null ? list(value.otherSets) : [];
  const pet = isObject(value.pet) ? value.pet : {};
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
    otherSets: others.flatMap((it) => readSet(it) ?? []).slice(0, MOST_SETS - 1),
    pet: { kind: name(pet.kind) ?? USUAL_PET.kind, evolution: name(pet.evolution) ?? USUAL_PET.evolution },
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
    farm: name(value.farm),
    // Teams from before there was a choice played in hard mode
    mode: value.mode === "normal" ? "normal" : "hard",
  };
}
