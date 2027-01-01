// What the page knows about the game: skills, armor, weapons, consumables and maps. All of it comes from the database of the
// repository and from the tables of `gw-data`, see server/facts.ts.

import type { Mode } from "./team";

/** A number of a skill: always the same, or one for each rank from 0 on. */
export type Grows = number | number[];

export interface Effect {
  /** With the names of numbers in braces, such as "damage: {amount}". */
  text: string;
  numbers: Record<string, Grows>;
  /** If its numbers go by another attribute than that of the skill. */
  attribute?: string;
}

export interface Skill {
  /** The number of the game, which templates and the simulation use. */
  id: number;
  name: string;
  profession: string | null;
  attribute: string | null;
  type: string;
  elite: boolean;
  /** Only for players, and not more than three on a bar. */
  pveOnly: boolean;
  energy: number | null;
  adrenaline: number | null;
  sacrifice: number | null;
  upkeep: number | null;
  overcast: number | null;
  activation: number | null;
  recharge: number | null;
  effects: Effect[];
  /** Whoever has it on the bar has a pet as well. */
  needsPet?: boolean;
}

export interface Attribute {
  /** The number of the game, for templates. */
  id: number;
  name: string;
  isPrimary: boolean;
}

export interface Profession {
  /** The number of the game, for templates. */
  id: number;
  name: string;
  armor: number;
  armorAgainst: { kind: string; armor: number }[];
  /** What all five pieces of its armor give together. */
  health: number;
  energy: number;
  energyArrows: number;
  /** The primary one first. */
  attributes: Attribute[];
}

export interface Given {
  what: string;
  amount: number | null;
  against?: string;
  onlyIf?: string;
  /** Percent. */
  chance?: number;
  /** Only the best one of a kind counts. */
  once?: boolean;
  text?: string;
  /** Attributes, conditions or kinds of damage. */
  of?: string[];
  /** The amount for each piece of armor, if it is not the same for all. */
  pieces?: Record<string, number>;
}

export type UpgradeKind = "runes" | "insignias" | "prefixes" | "suffixes" | "inscriptions" | "inherent";

export interface Upgrade {
  /** Its name in the original, by which the simulation knows it. */
  mod: string;
  digits: string;
  kind: UpgradeKind;
  name: string;
  profession: string | null;
  /** Kinds of weapons. */
  fits: string[];
  gives: Given[];
}

export interface Weapon {
  name: string;
  /** Upgrades go by it: all bows are "bow". */
  kind: string;
  /** Those that it can need. An anniversary weapon needs another one than all others of its type, and its damage goes by that. */
  attributes: { name: string; isAnniversary: boolean }[];
  damage: [number, number] | null;
  attackTime: number | null;
  hands: number;
  armor: number | null;
  energy: number | null;
  /** What becomes less for somebody without the rank that it needs. */
  withoutRank: Pick<Weapon, "damage" | "armor" | "energy">;
  /** Percent. */
  fasterRecharge: number | null;
}

export interface Consumable {
  /** The number of its effect, by which the simulation knows it. */
  effect: number;
  item: string;
  minutes: number;
  wholeParty: boolean;
  gives: { what: string; amount: number; of: string | null }[];
}

/** What can become a pet. */
export interface Animal {
  name: string;
  damageType: string;
  /** If dire ones have another one. */
  damageTypeIfDire: string | null;
  attackTime: number;
  /** Percent, as a pet. */
  fasterMove: number;
  /** Each fourth attack is this skill. */
  eachFourthAttack: string | null;
}

/** What a pet of level 20 has become. */
export interface Evolution {
  name: string;
  /** More or less than others have. */
  health: number;
  damage: [number, number];
}

export interface Hero {
  id: number;
  name: string;
  /** Nothing for mercenaries, who can have any. */
  profession: string | null;
}

/** Somebody in the party of a farm, as the file of its bot has them: docs/bot-format.md. */
export interface FarmMember {
  /** `null` for the player. */
  hero: string | null;
  profession: string;
  /** A template code. */
  build: string;
  gear: {
    items: { item: string; energy?: number; longer_enchantments?: number; armor_against?: Record<string, number> }[];
    insignias?: string;
    /** From the head down to the feet. */
    runes?: string[];
    /** With runes and headgear. */
    ranks?: Record<string, number>;
  } | null;
}

export interface Farm {
  /** The name of the map that it is on. */
  map: string;
  about: string | null;
  mode: Mode;
  /** The player first. */
  party: FarmMember[];
}

/** A map, a mission or a farm that the simulation can play. */
export interface GameMap {
  id: number;
  name: string;
  isMission: boolean;
  /** So many can go there at most, by the largest outpost next to it. Nothing if no way there is known. */
  party: number | null;
  modes: Record<Mode, OfMode>;
  /** Its bot plays with its own party, and only the foes that it wants to kill are told. */
  farm: Farm | null;
  /** Which part of it was recorded, if not all. */
  onlyPart: string | null;
}

export interface OfMode {
  /** By name, the most frequent first. */
  foes: { name: string; count: number }[];
  /** They stand where they were recorded in the other mode. */
  isSeenInOther: boolean;
  /** Of a mission: what each reward is given for. */
  rewards: Rewards | null;
}

/** Won in less than so many seconds, or with so many of those alive whom the party has to protect. */
export type Rewards = { masterBelow: number; expertBelow: number } | { masterAlive: number; expertAlive: number };

/** Those who bless the player. */
export type Side = "kurzick" | "luxon";

/** What the game gives every character of level 20 by itself. */
export interface Basics {
  health: number;
  energy: number;
  energyArrows: number;
  /** For each rank. */
  energyOfStorage: number;
  /** Runes, headgear, food and so on cannot bring an attribute any higher. */
  highestRank: number;
  /** With those of the quests. */
  attributePoints: number;
  /** What all ranks up to this one cost, from 0 on. */
  costs: number[];
  /** Skills that are only for PvE go by them. */
  titles: { name: string; highest: number }[];
  /** Only for the player. */
  blessings: { side: Side; effect: number; health: number; healthRegeneration: number }[];
}

/** Who plays the simulations: the program on the own computer, or the browser. Both give the same runs. */
export type Where = "server" | "browser";

export interface Facts {
  plays: Where;
  basics: Basics;
  professions: Profession[];
  skills: Skill[];
  /** Names of all skills of the game by their number, also of those nobody can put on a bar. */
  skillNames: Record<number, string>;
  upgrades: Upgrade[];
  weapons: Weapon[];
  consumables: Consumable[];
  heroes: Hero[];
  stones: string[];
  animals: Animal[];
  /** From the healthiest to the one that hits hardest. */
  evolutions: Evolution[];
  maps: GameMap[];
}
