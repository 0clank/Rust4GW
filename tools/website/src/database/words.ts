// How the database says what something is and where.

import type { NpcOf, PetOf, QuestOf, Ware } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { amount as written, count } from "../site/words";
import { classOf, partsOf, REFORGED, rewardKind, type DropKind, type Got, type OnMap, type RewardKind, type SkillNames } from "./model";

const and = new Intl.ListFormat("en-GB");
/** "A, B and C" */
export const listed = (words: readonly string[]) => and.format(words);

/** "A, B and 3 more" */
export const some = (words: readonly string[], most: number) =>
  words.length <= most ? listed(words) : `${words.slice(0, most).join(", ")} and ${words.length - most} more`;

/** "6 maps, most in Wajjun Bazaar" in two parts: the second one is quiet. */
export function whereWords(on: readonly OnMap[]): [string, string] {
  const [first] = on;
  if (!first) return ["", ""];
  return on.length === 1 ? [first.map.name, ""] : [`${on.length} maps`, `, most in ${first.map.name}`];
}

/** "a tiger", "an eagle" */
export const one = (name: string) => `${/^[aeiou]/i.test(name) ? "an" : "a"} ${name}`;

export const plural = (word: string) =>
  word.endsWith("s") ? word : /[^aeiou]y$/.test(word) ? `${word.slice(0, -1)}ies` : /(?:x|ch|sh)$/.test(word) ? `${word}es` : `${word}s`;

/** "5 Plague Idols", "2 Piles of Glittering Dust" */
export function several(amount: number, name: string): string {
  const [thing, ...of] = name.split(" of ");
  return count(amount, name, [plural(thing!), ...of].join(" of "));
}

export const DROP_KINDS: Record<DropKind, { name: string; one: string }> = {
  collector: { name: "For collectors", one: "Trophy for collectors" },
  unique: { name: "Unique weapons", one: "Unique item" },
  material: { name: "Crafting materials", one: "Crafting material" },
  other: { name: "Everything else", one: "Item" },
};

export const GOT: Record<Exclude<Got, "other">, string> = { weapon: "Weapon", shield: "Shield", focus: "Focus", armor: "Armor" };

/** The kinds of NPCs: many of them, one of them, and their sign. */
export const NPC_KINDS: Record<string, { many: string; one: string; sign: Glyph }> = {
  merchant: { many: "Merchants", one: "Merchant", sign: "bag" },
  collector: { many: "Collectors", one: "Collector", sign: "swap" },
  weapons: { many: "Weapons", one: "Weapons", sign: "swords" },
  armor: { many: "Armor", one: "Armor", sign: "cloth" },
  materials: { many: "Materials", one: "Materials", sign: "gem" },
  crafters: { many: "Crafters", one: "Crafter", sign: "hand" },
  runes: { many: "Runes", one: "Runes", sign: "spark" },
  dyes: { many: "Dyes", one: "Dyes", sign: "flesh" },
  scrolls: { many: "Scrolls", one: "Scrolls", sign: "book" },
  clothes: { many: "Clothes", one: "Clothes", sign: "cloth" },
  skills: { many: "Skill trainers", one: "Skill trainer", sign: "book" },
  pets: { many: "Pet tamers", one: "Pet tamer", sign: "paw" },
  travel: { many: "Travel", one: "Travel", sign: "route" },
  henchmen: { many: "Henchmen", one: "Henchman", sign: "team" },
  storage: { many: "Storage", one: "Storage", sign: "bag" },
  guild: { many: "Guilds", one: "Guild", sign: "flag" },
  guard: { many: "Guards", one: "Guard", sign: "swords" },
};
export const kindOf = (npc: Pick<NpcOf, "kind">) => NPC_KINDS[npc.kind] ?? { many: "Others", one: "", sign: "user" as Glyph };

/** Their prices change, so the wiki does not list what they have. */
const TRADERS = new Set(["materials", "runes", "dyes", "scrolls"]);
/** Of more things than this only their number is told. */
const MANY = 12;
/** What somebody gives, in a few words. */
export function gives(npc: Pick<NpcOf, "wares" | "kind">): string {
  const names = [...new Set(npc.wares.filter((it) => it.kind !== "skill").map((it) => it.name))];
  const skills = npc.wares.filter((it) => it.kind === "skill").length;
  if (names.length === 0) return skills > 0 ? count(skills, "skill") : TRADERS.has(npc.kind) ? kindOf(npc).many : "";
  return names.length > MANY ? count(names.length, "thing") : some(names, 2);
}

/** What everybody but a collector takes for it. */
export function takes(npc: Pick<NpcOf, "wares" | "kind">): string {
  const kinds = new Set(npc.wares.map((it) => it.kind));
  if (kinds.has("crafts") || kinds.has("armor")) return "Materials and gold";
  return kinds.has("sells") || kinds.has("skill") || TRADERS.has(npc.kind) ? "Gold" : "";
}

/** "Energy +12; needs 9 Illusion Magic; Health +30" as the need by itself and the other lines. */
export function detailsOf({ details }: Pick<Ware, "details">): { needs: string; lines: string[] } {
  const parts = (details ?? "").split(";").map((it) => it.trim()).filter(Boolean);
  const needs = parts.find((it) => /^needs /i.test(it)) ?? "";
  // The wiki has two effects in one line, and each begins with a capital after a bracket
  const lines = parts.filter((it) => it !== needs).flatMap((it) => it.split(/(?<=\)) (?=[A-Z])/));
  return { needs, lines };
}

/** "every 2 s" */
export const seconds = (value: number) => `${Number(value.toFixed(2))} s`;

/** "Slashing" for most, and what a dire one does as well. */
export const damageOf = ({ damage, damageIfDire }: Pick<PetOf, "damage" | "damageIfDire">) =>
  damageIfDire && damageIfDire !== damage ? `${damage}, ${damageIfDire} as a dire one` : damage;

/** What one can look for in the rewards of quests. */
export const REWARDS: Partial<Record<RewardKind, string>> = { skill: "Skill", points: "Skill or attribute points", hero: "Hero", title: "Title points", faction: "Faction", item: "Items" };
export const REWARD_SIGNS: Record<RewardKind, Glyph> = { experience: "spark", gold: "coins", skill: "book", points: "plus", hero: "team", title: "cup", faction: "flag", item: "bag", other: "check" };

/** "3,000 experience", "2 Lockpicks", "500 Luxon Faction" */
export function rewardWords(what: string, amount: number, kind: RewardKind): string {
  const { name } = partsOf(what);
  if (kind === "experience" || kind === "gold") return `${written(amount)} ${name.toLowerCase()}`;
  if (amount === 1) return kind === "other" ? what : name;
  return kind === "faction" ? `${written(amount)} ${name}` : several(amount, name);
}

/** What a quest gives besides experience and gold, in a few words. */
export function alsoGives(quest: Pick<QuestOf, "rewards">, skills: SkillNames): string {
  const all = quest.rewards
    .filter(([, , onlyIf]) => onlyIf !== REFORGED)
    .map((it) => ({ it, kind: rewardKind(it[0], skills) }))
    .filter(({ kind }) => kind !== "experience" && kind !== "gold");
  const words = all.filter(({ it, kind }) => classOf(it) === null && kind !== "other").map(({ it: [what, amount], kind }) => rewardWords(what, amount, kind));
  const ofClasses = all.filter(({ it }) => classOf(it) !== null);
  if (ofClasses.length > 0) words.push(ofClasses.every(({ kind }) => kind === "skill") ? "Skills for each class" : "Something for each class");
  return some([...new Set(words)], 2);
}

export interface Step {
  text: string;
  /** Such as "Bonus". Nothing: it has to be done from the beginning on. */
  mark: string | null;
}
const MARKS: Record<string, string> = { bonus: "Bonus", optional: "Optional", added: "Comes later" };
/** The quest log marks steps with "*BONUS*", "Optional:", "Bonus Objective:" and "ADDED:". */
export function stepOf(step: string): Step {
  const [all, mark] = /^\*? ?(bonus|optional|added)(?: objective)? ?(?:\*:?|[:.]) ?/i.exec(step) ?? [];
  return all ? { text: step.slice(all.length), mark: MARKS[mark!.toLowerCase()]! } : { text: step, mark: null };
}
