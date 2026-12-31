// What the pages of the database know, as the server makes it from world/world.db and world/ground.db: server/database.ts.

import type { Story } from "../campaign/story";
import type { What } from "../map-viewer/names";
import type { Sources } from "../shopping-list/sources";

export interface MapOf {
  /** The number of the game. */
  id: number;
  /** Its part of an address, such as `wajjun-bazaar`. */
  slug: string;
  name: string;
  /** Tells maps with the same name apart. */
  what: What | null;
  region: string | null;
  campaign: string | null;
  /** The key of its continent in the map viewer, such as `cantha`. */
  continent: string | null;
  /** How many foes were recorded in each mode. */
  foes: { normal: number; hard: number };
  hasGround: boolean;
  /** What to add to the X and Y of the map to get those of its continent. */
  at: [east: number, north: number] | null;
  /** The exits of outposts that lead here, only of maps with foes. `out` is the exit in the outpost, and `back` the one here that leads back. */
  from?: Entrance[];
}

/** The outpost of a mission that has another ground. The number of the map stands for the mission. */
export type OutpostGround = `outpost-${number}`;
export const outpostGround = (map: number): OutpostGround => `outpost-${map}`;

export interface Entrance {
  outpost: number;
  name: string;
  out: [x: number, y: number];
  back: [x: number, y: number];
}

export interface Maps {
  maps: MapOf[];
}

/** Where something is by the wiki. `map` is missing if the game has no number for it here. */
export interface PlaceOf {
  name: string;
  map: number | null;
  region: string | null;
  campaign: string | null;
}

export interface SkillOf {
  name: string;
  profession: string | null;
  elite: boolean;
  /** Such as "Hex Spell". */
  type: string;
  /** Whether players can have it. The others are only for foes. */
  isForPlayers: boolean;
  /** Seconds. Nothing: at once, or as long as an attack. */
  cast?: number;
  /** How far its harm reaches: "adjacent", "nearby" and so on. Nothing: only one. */
  area?: string;
  /** What else it does to its foes: `knock_down`, and the names of conditions. */
  does?: string[];
}

/** Where it was seen: the map, 1 in hard mode and 0 in normal mode, the level, and X and Y. */
export type Spot = [map: number, hard: 0 | 1, level: number, x: number, y: number];

export interface FoeOf {
  slug: string;
  name: string;
  profession: string | null;
  secondary: string | null;
  creature: string | null;
  boss: boolean;
  fleshy: boolean | null;
  /** The level in normal mode, and in hard mode if the wiki has it. */
  levels: [normal: number, hard: number | null][];
  /** By their place in `skills`, and when it only has them sometimes, when. */
  skills: [skill: number, onlyIf?: string][];
  /** By their place in `places`: where the wiki has it. */
  places: number[];
  /** By their name in the list of items. */
  drops: [item: string, onlyIf?: string][];
  spots: Spot[];
  /** Bosses from a list, whose places are only about right. */
  about: { map: number; x: number; y: number; hardOnly: boolean; seldom: boolean; when: string[] }[];
  armies: string[];
  /** Against kinds of damage, as the wiki has it. */
  armor: [damage: string, armor: number][];
  /** The level that this armor is for. */
  armorLevel: number | null;
  /** Kinds of damage that do more and less to it. */
  weak: string[];
  resists: string[];
  ranks: { normal: [string, number][]; hard: [string, number][] };
  /** Its most usual health from recordings, for each level in hard mode. */
  health: [level: number, health: number][];
  note: string | null;
  /** The name of its picture in the wiki. */
  picture: string | null;
  source: string;
}

export interface Level {
  level: number;
  health: number;
  moreInHardMode: number;
  armor: number;
}

export interface Foes {
  skills: SkillOf[];
  places: PlaceOf[];
  levels: Level[];
  foes: FoeOf[];
}

export interface ItemOf {
  slug: string;
  name: string;
  kind: "unique" | "material" | "rare material" | null;
  /** How many kinds of foes drop it. */
  foes: number;
  /** Who takes it for something, by their place in the list of NPCs, and for how many things. */
  taken: [npc: string, things: number][];
  source: string;
}

export interface Items {
  items: ItemOf[];
}

export interface Ware {
  kind: "sells" | "collector" | "crafts" | "armor" | "skill";
  name: string;
  details: string | null;
  gold: number | null;
  costs: [item: string, amount: number][];
}

export interface NpcOf {
  slug: string;
  name: string;
  /** What it is most of all, as in the map viewer. */
  kind: string;
  /** All that it does, by the wiki. */
  services: string[];
  profession: string | null;
  places: [place: number, onlyIf?: string][];
  /** Where it was recorded: the map, X and Y. */
  spots: [map: number, x: number, y: number][];
  wares: Ware[];
  /** Its quests, and whether one gets them there. Without a page of ours, `slug` is missing. */
  quests: [name: string, gives: boolean, slug?: string][];
  picture: string | null;
  source: string | null;
}

export interface Npcs {
  places: PlaceOf[];
  npcs: NpcOf[];
}

export interface PetOf {
  slug: string;
  name: string;
  /** Our own word for its kind, such as "cat". */
  family: string;
  damage: string;
  damageIfDire: string | null;
  attackTime: number;
  /** Percent. */
  fasterMove: number;
  /** A skill that each fourth attack is. */
  fourthAttack: string | null;
  places: [place: number, level: number][];
  spots: [map: number, level: number, x: number, y: number][];
  picture: string | null;
  source: string;
}

export interface Pets {
  places: PlaceOf[];
  evolutions: { name: string; health: number; damage: [least: number, most: number] }[];
  pets: PetOf[];
}

export const QUEST_KINDS = ["main", "side", "mission", "festival"] as const;
export type QuestKind = (typeof QUEST_KINDS)[number];

export interface QuestOf {
  slug: string;
  name: string;
  kind: QuestKind;
  campaign: string | null;
  /** Its part of the main story of a campaign, and its place in the order of that. */
  story: { campaign: string; chapter: string; place: number } | null;
  /** The only classes that it is for. Without any, it is for all. */
  classes: string[];
  isRepeatable: boolean;
  /** Without a party. */
  isAlone: boolean;
  /** The game calls it difficult. */
  isMaster: boolean;
  needs: { kind: string; text: string }[];
  /** The names of the quests and missions before and after it. A few of them are no quests, and have no page. */
  before: string[];
  after: string[];
  steps: string[];
  rewards: [what: string, amount: number, onlyIf?: string][];
  /** Who has to do with it, by their place in the list of NPCs. */
  npcs: [npc: string, gives: boolean][];
  /** Where a mission is, by its place in `places`. Quests begin where somebody gives them. */
  place: number | null;
  source: string;
}

export interface Quests {
  places: PlaceOf[];
  quests: QuestOf[];
}

export const RARITIES = ["white", "blue", "purple", "gold", "green"] as const;
export type Rarity = (typeof RARITIES)[number];

/** A recorded run in which the area was vanquished, or nearly. */
export interface RunOf {
  map: number;
  /** How many went there, with the player. */
  party: number;
  /** Until the last foe died. */
  seconds: number;
  killed: number;
  coins: number;
  /** What lay on the ground, by its color. */
  items: Partial<Record<Rarity, number>>;
}

export interface Runs {
  runs: RunOf[];
  /** Those in which only a part of the area was killed: farms, and vanquishes that somebody gave up. */
  parts: RunOf[];
}

/** The ground of a map from above. Y grows to the north, so it is upside down in a picture. */
export interface Outline {
  west: number;
  south: number;
  east: number;
  north: number;
  /** For an SVG, in the X and Y of the map. */
  path: string;
  /** The same of more ground, where our bots walk although nobody else is known to be there: many missions have the number of their outpost. */
  walked?: string;
}

/** Where one can walk on a map, as squares from its south-west corner on, one row after the other. */
export interface Floor {
  west: number;
  south: number;
  /** The side of a square. */
  size: number;
  columns: number;
  rows: number;
  /** How many squares in a row are no ground, then how many are, and so on. */
  runs: number[];
}

export type FoundKind = "map" | "foe" | "elite" | "item" | "pet" | "npc" | "quest";

/** What the search knows of one thing: its kind, its part of the address, its name, and some words that tell it from others. */
export type Found = [kind: FoundKind, slug: string, name: string, about: string];

/** What the start page shows of the database. */
export interface Start {
  counts: { maps: number; foes: number; items: number; pets: number; npcs: number; quests: number };
  /** An example for a picture: where its foes stand in hard mode. */
  map: { id: number; slug: string; name: string; foes: [x: number, y: number][] };
  /** The farms with the most gold items, and how many in an hour. */
  farms: [name: string, gold: number][];
  /** Those that players can have, by the numbers of the game. */
  skills: [id: number, name: string, profession: string | null, elite: 0 | 1][];
}

/** All files of the server with the types of what is in them. */
export interface Files {
  maps: Maps;
  foes: Foes;
  items: Items;
  npcs: Npcs;
  pets: Pets;
  quests: Quests;
  runs: Runs;
  /** The main quests and missions of the campaigns. */
  story: Story;
  /** Where skills, runes and insignias are from. */
  sources: Sources;
  names: Found[];
  start: Start;
}

/** All of them are below this address. */
export const DATA = "/data/";

const accents = /[\u0300-\u036f]/g;

/** A name as it is in an address: "Sun, the Quivering" is `sun-the-quivering`. */
export const slugOf = (name: string) =>
  name.normalize("NFD").replace(accents, "").toLowerCase().replace(/['"]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/** Foes that stand together, with their average number: `groups-239.json`, only of hard mode. */
export interface Group {
  /** As in the map viewer. */
  number: number;
  x: number;
  y: number;
  foes: { name: string; count: number; boss: boolean }[];
}
