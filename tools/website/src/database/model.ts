// What the lists of the database go by: where something is, and which of it a filter wants. Without anything of the page, so that it can be
// tested.

import { slugOf, type FoeOf, type Foes, type ItemOf, type MapOf, type NpcOf, type Npcs, type PetOf, type PlaceOf, type QuestOf, type Quests, type QuestKind, type SkillOf, type Ware } from "../site/data";
import type { Mode } from "../site/now";
import { CAMPAIGNS } from "../site/quests";
import { CLASSES } from "../site/words";

/** How many of something stand on a map. */
export interface OnMap {
  map: MapOf;
  count: number;
}

/** The maps with the most first. */
export function onMaps(maps: ReadonlyMap<number, MapOf>, all: Iterable<number>): OnMap[] {
  const counts = new Map<number, number>();
  for (const id of all) counts.set(id, (counts.get(id) ?? 0) + 1);
  return [...counts]
    .flatMap(([id, count]) => {
      const map = maps.get(id);
      return map ? [{ map, count }] : [];
    })
    .sort((a, b) => b.count - a.count || a.map.name.localeCompare(b.map.name));
}

const isIn = (mode: Mode) => (mode === "hard" ? 1 : 0);

/** Where a kind of foe was recorded in this mode. */
export const spotsIn = (foe: Pick<FoeOf, "spots">, mode: Mode) => foe.spots.filter(([, hard]) => hard === isIn(mode));

/** Its levels in this mode, from the lowest to the highest: by the wiki, or else as recorded. */
export function levelsIn(foe: Pick<FoeOf, "levels" | "spots">, mode: Mode): number[] {
  const known = foe.levels.map(([normal, hard]) => (mode === "hard" ? hard : normal)).filter((it) => it !== null);
  const all = known.length > 0 ? known : spotsIn(foe, mode).map(([, , level]) => level);
  return [...new Set(all)].sort((a, b) => a - b);
}

/** "26", or "24 to 28". */
export const range = (levels: readonly number[]) =>
  levels.length === 0 ? "" : levels.length === 1 ? String(levels[0]) : `${levels[0]} to ${levels.at(-1)}`;

const plain = (text: string) => text.normalize("NFD").replace(/[\u0300-\u036f'"]/g, "").toLowerCase();
/** Whether one of these has the words in it. */
export const says = (wanted: string, ...all: (string | null | undefined)[]) => {
  const text = plain(wanted).trim();
  return text === "" || all.some((it) => it && plain(it).includes(text));
};

/** Where something is, by the wiki and by recordings together. */
export interface Where {
  regions: Set<string>;
  campaigns: Set<string>;
  /** The numbers of the maps. */
  maps: Set<number>;
}

export function whereOf(maps: ReadonlyMap<number, MapOf>, places: readonly PlaceOf[], spots: Iterable<number>): Where {
  const where: Where = { regions: new Set(), campaigns: new Set(), maps: new Set() };
  const add = ({ region, campaign }: { region: string | null; campaign: string | null }) => {
    if (region) where.regions.add(region);
    if (campaign) where.campaigns.add(campaign);
  };
  for (const place of places) {
    add(place);
    if (place.map !== null) where.maps.add(place.map);
  }
  for (const id of spots) {
    where.maps.add(id);
    const map = maps.get(id);
    if (map) add(map);
  }
  return where;
}

const LATER_STORY = " (Winds of Change)";
/** The names of places, each once. The wiki also has those of a later story, on the same maps. */
export function namesOf(places: Iterable<string>): string[] {
  const all = new Set(places);
  return [...all].filter((it) => !it.endsWith(LATER_STORY) || !all.has(it.slice(0, -LATER_STORY.length)));
}

/** What all filters of a place ask for. */
export interface WantedPlace {
  campaign: string | null;
  region: string | null;
  map: number | null;
}

export const isAt = (where: Where, { campaign, region, map }: WantedPlace) =>
  (campaign === null || where.campaigns.has(campaign)) && (region === null || where.regions.has(region)) && (map === null || where.maps.has(map));

// Foes

export interface FoeRow {
  foe: FoeOf;
  where: Where;
  levels: number[];
  /** Recorded, in the chosen mode. */
  on: OnMap[];
  spots: number;
  /** Elite skills that players can have. Only bosses have them for a Signet of Capture. */
  elites: SkillOf[];
}

export function foeRows({ foes, places, skills }: Foes, maps: ReadonlyMap<number, MapOf>, mode: Mode): FoeRow[] {
  return foes.map((foe) => {
    const spots = spotsIn(foe, mode);
    return {
      foe,
      where: whereOf(maps, foe.places.map((at) => places[at]!), [...foe.spots.map(([map]) => map), ...foe.about.map((it) => it.map)]),
      levels: levelsIn(foe, mode),
      on: onMaps(maps, spots.map(([map]) => map)),
      spots: spots.length,
      elites: [...new Set(foe.skills.map(([at]) => at))].map((at) => skills[at]!).filter((it) => it.elite && it.isForPlayers),
    };
  });
}

export const canCapture = ({ foe, elites }: FoeRow) => foe.boss && elites.length > 0;

export type DropKind = "unique" | "collector" | "material" | "other";
export const dropKind = ({ kind, taken }: Pick<ItemOf, "kind" | "taken">): DropKind =>
  kind === "unique" ? "unique" : kind !== null ? "material" : taken.length > 0 ? "collector" : "other";

const FIRST_DROPS: DropKind[] = ["unique", "collector", "other", "material"];
/** What a foe drops, each item once, and what is special first. */
export function dropsOf(foe: Pick<FoeOf, "drops">, items: ReadonlyMap<string, ItemOf>): { name: string; item: ItemOf | undefined; onlyIf: string | undefined }[] {
  const rank = (item: ItemOf | undefined) => FIRST_DROPS.indexOf(item ? dropKind(item) : "other");
  return [...new Map(foe.drops.map(([name, onlyIf]) => [name, onlyIf]))]
    .map(([name, onlyIf]) => ({ name, item: items.get(name), onlyIf }))
    .sort((a, b) => rank(a.item) - rank(b.item));
}

export interface WantedFoe extends WantedPlace {
  text: string;
  isBoss: boolean;
  profession: string | null;
  creature: string | null;
  levels: [least: number, most: number] | null;
  drops: DropKind | null;
  isRecorded: boolean;
  /** The part of the address of a skill. */
  skill: string | null;
}

export function isWantedFoe(row: FoeRow, wanted: WantedFoe, items: ReadonlyMap<string, ItemOf>, skills: readonly SkillOf[], places: readonly PlaceOf[]): boolean {
  const { foe, levels } = row;
  if (wanted.isBoss && !foe.boss) return false;
  if (wanted.profession !== null && foe.profession !== wanted.profession) return false;
  if (wanted.creature !== null && foe.creature !== wanted.creature) return false;
  if (wanted.levels && !levels.some((it) => it >= wanted.levels![0] && it <= wanted.levels![1])) return false;
  if (wanted.isRecorded && row.spots === 0) return false;
  if (!isAt(row.where, wanted)) return false;
  if (wanted.drops !== null && !foe.drops.some(([item]) => items.has(item) && dropKind(items.get(item)!) === wanted.drops)) return false;
  if (wanted.skill !== null && !foe.skills.some(([at]) => slugOf(skills[at]!.name) === wanted.skill)) return false;
  return says(
    wanted.text,
    foe.name,
    ...foe.armies,
    ...foe.drops.map(([item]) => item),
    ...foe.skills.map(([at]) => skills[at]!.name),
    ...foe.places.map((at) => places[at]!.name),
  );
}

// Items

export interface Dropping {
  row: FoeRow;
  onlyIf: string | undefined;
}

export interface ItemRow {
  item: ItemOf;
  /** Those who stand on recorded maps first, and of them the ones who stand there most often. */
  from: Dropping[];
  on: OnMap[];
  spots: number;
  /** Where one of those who drop it is, recorded or not. */
  where: Where;
}

export function itemRows(items: readonly ItemOf[], foes: readonly FoeRow[], maps: ReadonlyMap<number, MapOf>, mode: Mode): ItemRow[] {
  const from = new Map<string, Dropping[]>();
  for (const row of foes) {
    for (const [item, onlyIf] of row.foe.drops) {
      const all = from.get(item);
      if (all) all.push({ row, onlyIf });
      else from.set(item, [{ row, onlyIf }]);
    }
  }
  return items.map((item) => {
    const all = (from.get(item.name) ?? []).sort((a, b) => b.row.spots - a.row.spots || a.row.foe.name.localeCompare(b.row.foe.name));
    const on = onMaps(maps, all.flatMap(({ row }) => spotsIn(row.foe, mode).map(([map]) => map)));
    const where: Where = { regions: new Set(), campaigns: new Set(), maps: new Set() };
    for (const { row } of all) {
      for (const key of ["regions", "campaigns"] as const) for (const it of row.where[key]) where[key].add(it);
      for (const it of row.where.maps) where.maps.add(it);
    }
    return { item, from: all, on, spots: on.reduce((sum, it) => sum + it.count, 0), where };
  });
}

/** What somebody gets for an item: a weapon, a shield, something for the other hand, armor, or anything else. */
export type Got = "weapon" | "shield" | "focus" | "armor" | "other";
export function gotOf({ name, details }: Pick<Ware, "name" | "details">): Got {
  const text = details ?? "";
  if (/damage|dmg/i.test(text) && /\d+-\d+/.test(text)) return "weapon";
  if (/^energy \+/i.test(text)) return "focus";
  if (/^armor: ?\d+.*needs \d+/i.test(text) || /\b(?:shield|aegis|buckler|defender)\b/i.test(name)) return "shield";
  if (/armor/i.test(text) || /\b(?:armor|vest|tunic|gloves|gauntlets|boots|leggings|pants|cuirass|sandals|shoes|raiment|handwraps)\b/i.test(name)) return "armor";
  return "other";
}

export interface WantedItem extends WantedPlace {
  text: string;
  kind: DropKind | null;
  creature: string | null;
  profession: string | null;
  gets: Got | null;
  fromBoss: boolean;
  isRecorded: boolean;
}

export function isWantedItem({ item, from, spots, where }: ItemRow, wanted: WantedItem, wares: (item: ItemOf) => Ware[]): boolean {
  if (wanted.kind !== null && dropKind(item) !== wanted.kind) return false;
  if (wanted.isRecorded && spots === 0) return false;
  if (!isAt(where, wanted)) return false;
  if (wanted.fromBoss && !from.some(({ row }) => row.foe.boss)) return false;
  if (wanted.creature !== null && !from.some(({ row }) => row.foe.creature === wanted.creature)) return false;
  if (wanted.profession !== null && !from.some(({ row }) => row.foe.profession === wanted.profession)) return false;
  if (wanted.gets !== null && !wares(item).some((it) => gotOf(it) === wanted.gets)) return false;
  return says(wanted.text, item.name, ...from.map(({ row }) => row.foe.name));
}

// Pets

export interface PetRow {
  pet: PetOf;
  where: Where;
  levels: number[];
  on: OnMap[];
  /** The names of all maps with it, recorded ones first. */
  names: string[];
}

export function petRows(pets: readonly PetOf[], places: readonly PlaceOf[], maps: ReadonlyMap<number, MapOf>): PetRow[] {
  return pets.map((pet) => {
    const on = onMaps(maps, pet.spots.map(([map]) => map));
    const levels = pet.places.length > 0 ? pet.places.map(([, level]) => level) : pet.spots.map(([, level]) => level);
    return {
      pet,
      where: whereOf(maps, pet.places.map(([at]) => places[at]!), pet.spots.map(([map]) => map)),
      levels: [...new Set(levels)].sort((a, b) => a - b),
      on,
      names: namesOf([...on.map((it) => it.map.name), ...pet.places.map(([at]) => places[at]!.name)]),
    };
  });
}

/** Whether two pets fight in the same way, so that only their looks tell them apart. */
export const fightsLike = (one: PetOf, other: PetOf) =>
  one.damage === other.damage &&
  one.damageIfDire === other.damageIfDire &&
  one.attackTime === other.attackTime &&
  one.fasterMove === other.fasterMove &&
  one.fourthAttack === other.fourthAttack;

export interface WantedPet extends WantedPlace {
  text: string;
  family: string | null;
  damage: string | null;
  isFast: boolean;
  levels: [least: number, most: number] | null;
  isRecorded: boolean;
}

export function isWantedPet({ pet, where, levels, on, names }: PetRow, wanted: WantedPet): boolean {
  if (wanted.family !== null && pet.family !== wanted.family) return false;
  if (wanted.damage !== null && pet.damage !== wanted.damage) return false;
  if (wanted.isFast && pet.attackTime >= USUAL_ATTACK) return false;
  if (wanted.levels && !levels.some((it) => it >= wanted.levels![0] && it <= wanted.levels![1])) return false;
  if (wanted.isRecorded && on.length === 0) return false;
  return isAt(where, wanted) && says(wanted.text, pet.name, pet.family, ...names);
}
/** Seconds. */
export const USUAL_ATTACK = 2;

// NPCs

/** Those who trade, by their kinds. */
export const TRADES = ["merchant", "collector", "weapons", "armor", "materials", "crafters", "runes", "dyes", "scrolls", "clothes"];
/** The other kinds that somebody looks for. */
export const HELP = ["skills", "pets", "travel", "henchmen", "storage", "guild"];

export interface NpcRow {
  npc: NpcOf;
  where: Where;
  on: OnMap[];
  /** The names of all places, recorded ones first. */
  names: string[];
  /** What a collector wants, and how many of it. */
  takes: [item: string, amount: number] | null;
}

export function npcRows(npcs: readonly NpcOf[], places: readonly PlaceOf[], maps: ReadonlyMap<number, MapOf>): NpcRow[] {
  return npcs.map((npc) => {
    const on = onMaps(maps, npc.spots.map(([map]) => map));
    return {
      npc,
      where: whereOf(maps, npc.places.map(([at]) => places[at]!), npc.spots.map(([map]) => map)),
      on,
      names: namesOf([...on.map((it) => it.map.name), ...npc.places.map(([at]) => places[at]!.name)]),
      takes: npc.wares.find((it) => it.kind === "collector")?.costs[0] ?? null,
    };
  });
}

export interface WantedNpc extends WantedPlace {
  text: string;
  /** A kind, or all who trade. */
  kind: string | null;
  givesQuests: boolean;
  /** The name of an item. */
  takes: string | null;
  gives: Got | null;
  profession: string | null;
  isRecorded: boolean;
}
export const ALL_TRADES = "trade";

/** Which class each attribute belongs to, for "needs 9 Curses". */
export const ATTRIBUTES: ReadonlyMap<string, string> = new Map(
  Object.entries({
    warrior: ["Strength", "Axe Mastery", "Hammer Mastery", "Swordsmanship", "Tactics"],
    ranger: ["Expertise", "Beast Mastery", "Marksmanship", "Wilderness Survival"],
    monk: ["Divine Favor", "Healing Prayers", "Protection Prayers", "Smiting Prayers"],
    necromancer: ["Soul Reaping", "Blood Magic", "Curses", "Death Magic"],
    mesmer: ["Fast Casting", "Domination Magic", "Illusion Magic", "Inspiration Magic"],
    elementalist: ["Energy Storage", "Air Magic", "Earth Magic", "Fire Magic", "Water Magic"],
    assassin: ["Critical Strikes", "Dagger Mastery", "Deadly Arts", "Shadow Arts"],
    ritualist: ["Spawning Power", "Channeling Magic", "Communing", "Restoration Magic"],
    paragon: ["Leadership", "Command", "Motivation", "Spear Mastery"],
    dervish: ["Mysticism", "Earth Prayers", "Scythe Mastery", "Wind Prayers"],
  }).flatMap(([profession, attributes]) => attributes.map((it) => [it, profession] as const)),
);

/** Which class something is for: "Warrior Elite Sunspear armor", or "needs 9 Curses". */
export function isFor(ware: Ware, profession: string, attributes: ReadonlyMap<string, string>): boolean {
  if (ware.name.toLowerCase().startsWith(profession)) return true;
  const needed = /needs \d+ ([A-Z][A-Za-z ]+)/.exec(ware.details ?? "")?.[1]?.trim();
  return needed !== undefined && attributes.get(needed) === profession;
}

export function isWantedNpc(row: NpcRow, wanted: WantedNpc, attributes: ReadonlyMap<string, string>): boolean {
  const { npc, where, on, names } = row;
  if (wanted.kind === ALL_TRADES ? !TRADES.includes(npc.kind) : wanted.kind !== null && npc.kind !== wanted.kind) return false;
  if (wanted.givesQuests && !npc.quests.some(([, gives]) => gives)) return false;
  if (wanted.isRecorded && on.length === 0) return false;
  if (!isAt(where, wanted)) return false;
  if (wanted.takes !== null && !npc.wares.some((it) => it.costs.some(([item]) => item === wanted.takes))) return false;
  const wares = npc.wares.filter((it) => wanted.gives === null || (it.kind !== "skill" && gotOf(it) === wanted.gives));
  if (wanted.gives !== null && wares.length === 0) return false;
  if (wanted.profession !== null && !wares.some((it) => isFor(it, wanted.profession!, attributes))) return false;
  return says(wanted.text, npc.name, ...npc.services, ...names, ...npc.wares.map((it) => it.name), ...npc.quests.map(([quest]) => quest));
}

// Quests

export type RewardKind = "experience" | "gold" | "skill" | "points" | "hero" | "title" | "faction" | "item" | "other";
/** By name. Without the skills, those would be items. */
export type SkillNames = ReadonlyMap<string, unknown>;

/** "Deadly Cesta (Truncheon skin)" in two parts. */
export function partsOf(what: string): { name: string; more: string } {
  const [name, ...more] = what.split(/ \((?=.*\))/);
  return { name: name!, more: more.map((it) => it.replace(/\)$/, "")).join(", ") };
}

/** More words than this are a sentence about what happens. */
const LONGEST_NAME = 6;
export function rewardKind(what: string, skills: SkillNames): RewardKind {
  const { name } = partsOf(what);
  if (name === "Experience") return "experience";
  if (name === "Gold") return "gold";
  if (skills.has(name)) return "skill";
  if (/joins your party|^hero: /i.test(name)) return "hero";
  if (name.split(" ").length > LONGEST_NAME || /^can be | (?:unlocked|available)\b/i.test(name)) return "other";
  if (/^(?:skill|attribute) points?$/i.test(name)) return "points";
  if (/\b(?:reputation|promotion|lightbringer) points\b/i.test(name)) return "title";
  return / faction$/i.test(name) ? "faction" : "item";
}

/** Only in the mode of the game with more rewards. */
export const REFORGED = "Reforged Mode only";
type Reward = QuestOf["rewards"][number];
/** Whether a reward is only for one class. */
export const classOf = ([, , onlyIf]: Reward) => (onlyIf && CLASSES.includes(onlyIf) ? onlyIf : null);

/** So much of it for everybody, or else for some. */
function most(quest: QuestOf, what: string): number {
  const own = quest.rewards.filter(([name, , onlyIf]) => name === what && onlyIf !== REFORGED);
  const all = own.filter(([, , onlyIf]) => !onlyIf);
  return Math.max(0, ...(all.length > 0 ? all : own).map(([, amount]) => amount));
}

export interface QuestRow {
  quest: QuestOf;
  givers: NpcOf[];
  /** Everybody else who has to do with it. */
  others: NpcOf[];
  /** Where it begins, or where the mission is. */
  where: Where;
  on: OnMap[];
  /** The maps on which it begins. A mission has a map of its own name, so this is its region. */
  names: string[];
  experience: number;
  gold: number;
  rewards: Set<RewardKind>;
}

const BEFORE_THE_SEARING = "Ascalon (pre-Searing)";

/**
 * Where somebody stands who gives a quest: not where they only are for a while, such as during another quest. Some go along through a whole
 * campaign. Of their places, those count that fit to what is known about the quest.
 */
function usually(npc: NpcOf, quest: QuestOf, places: readonly PlaceOf[]): { places: PlaceOf[]; spots: NpcOf["spots"] } {
  const { story } = quest;
  const isBefore = story?.chapter === "Ascalon before the Searing" || quest.needs.some((it) => it.text === "Character in pre-Searing");
  const fits: ((it: PlaceOf) => boolean)[] = [
    // The wiki also names quests as places, and those have no region
    (it) => it.region !== null,
    (it) => it.campaign === (story?.campaign ?? quest.campaign),
    (it) => (it.region === BEFORE_THE_SEARING) === isBefore,
    // "Echovald Forest, one of two ways"
    (it) => story !== null && story.chapter.startsWith(it.region!),
  ];
  const always = npc.places.filter(([, onlyIf]) => !onlyIf).map(([at]) => places[at]!);
  let own = always.length > 0 ? always : npc.places.map(([at]) => places[at]!);
  for (const fit of fits) {
    const some = own.filter(fit);
    if (some.length > 0) own = some;
  }
  const others = new Set(npc.places.map(([at]) => places[at]!.map).filter((map) => map !== null && !own.some((it) => it.map === map)));
  return { places: own, spots: npc.spots.filter(([map]) => !others.has(map)) };
}

export function questRows({ quests, places: ofMissions }: Quests, { npcs, places }: Npcs, maps: ReadonlyMap<number, MapOf>, skills: SkillNames): QuestRow[] {
  const bySlug = new Map(npcs.map((it) => [it.slug, it]));
  return quests.map((quest) => {
    const people = (gives: boolean) => quest.npcs.filter((it) => it[1] === gives).flatMap(([slug]) => bySlug.get(slug) ?? []);
    const givers = people(true);
    const usual = givers.map((it) => usually(it, quest, places));
    const own = quest.place === null ? usual.flatMap((it) => it.places) : [ofMissions[quest.place]!];
    const spots = usual.flatMap((it) => it.spots).map(([map]) => map);
    const on = onMaps(maps, spots);
    return {
      quest,
      givers,
      others: people(false),
      where: whereOf(maps, own, spots),
      on,
      names: quest.kind === "mission" ? own.flatMap((it) => it.region ?? []) : namesOf([...on.map((it) => it.map.name), ...own.map((it) => it.name)]),
      experience: most(quest, "Experience"),
      gold: most(quest, "Gold"),
      rewards: new Set(quest.rewards.filter(([, , onlyIf]) => onlyIf !== REFORGED).map(([what]) => rewardKind(what, skills))),
    };
  });
}

/** The main story of each campaign in its order, and the others after it. */
export function byStory({ quest: a }: QuestRow, { quest: b }: QuestRow): number {
  const at = (it: QuestOf) => {
    const place = CAMPAIGNS.indexOf(it.story?.campaign ?? it.campaign ?? "");
    return place < 0 ? CAMPAIGNS.length : place;
  };
  const place = (it: QuestOf) => it.story?.place ?? Infinity;
  return at(a) - at(b) || (place(a) === place(b) ? 0 : place(a) - place(b)) || a.name.localeCompare(b.name);
}

export interface WantedQuest extends WantedPlace {
  text: string;
  kind: QuestKind | null;
  profession: string | null;
  reward: RewardKind | null;
  isRepeatable: boolean;
  isAlone: boolean;
  isMaster: boolean;
}

export function isWantedQuest(row: QuestRow, wanted: WantedQuest): boolean {
  const { quest, where, givers, others, names, rewards } = row;
  if (wanted.kind !== null && quest.kind !== wanted.kind) return false;
  if (wanted.profession !== null && !quest.classes.includes(wanted.profession)) return false;
  if (wanted.reward !== null && !rewards.has(wanted.reward)) return false;
  if ((wanted.isRepeatable && !quest.isRepeatable) || (wanted.isAlone && !quest.isAlone) || (wanted.isMaster && !quest.isMaster)) return false;
  // Whoever gives a quest can stand in another campaign than the one it belongs to
  const { campaign, ...place } = wanted;
  if (campaign !== null && quest.campaign !== campaign && !(quest.campaign === null && where.campaigns.has(campaign))) return false;
  if (!isAt(where, { ...place, campaign: null })) return false;
  return says(wanted.text, quest.name, ...names, ...[...givers, ...others].map((it) => it.name), ...quest.rewards.map(([what]) => what), ...quest.steps);
}

/** Those that follow on a quest or come before it, with their pages if they have one. */
export const linked = (names: readonly string[], all: ReadonlyMap<string, QuestRow>) => names.map((name) => ({ name, row: all.get(slugOf(name)) }));
