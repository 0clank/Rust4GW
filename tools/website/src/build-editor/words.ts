// What upgrades and consumables give, and what a member has, in short words.

import type { Consumable, Given, Upgrade, Weapon } from "./facts";
import { capital } from "../site/words";
import type { Game, Numbers } from "./numbers";
import { PIECES, type Held, type Member, type Piece, type Use } from "./team";

export const PIECE_NAMES: Record<Piece, string> = { head: "Head", chest: "Chest", hands: "Hands", legs: "Legs", feet: "Feet" };

const signed = (points: number) => (points > 0 ? `+${points}` : `−${Math.abs(points)}`);

const EFFECTS: Record<string, (points: string, of: string) => string> = {
  armor: (points) => `${points} armor`,
  armor_penetration: (points) => `${points.slice(1)}% armor penetration`,
  damage_percent: (points) => `${points}% damage`,
  damage_type: (_, of) => `${of} damage`,
  double_adrenaline: () => "double adrenaline",
  energy: (points) => `${points} energy`,
  energy_on_hit: (points) => `${points} energy with each hit`,
  energy_regeneration: (points) => `${points} energy regeneration`,
  faster_attack: (points) => `${points}% attack speed`,
  faster_casting: (points) => `${points}% faster casting`,
  faster_move: (points) => `${points}% movement speed`,
  faster_recharge: (points) => `${points}% faster recharge`,
  health: (points) => `${points} health`,
  health_regeneration: (points) => `${points} health regeneration`,
  immune: (points, of) => `${points.slice(1)}% of ${of} kept off`,
  less_damage_taken: (points) => `−${points.slice(1)} damage taken`,
  less_physical_damage: (points) => `−${points.slice(1)} physical damage taken`,
  life_stealing: (points) => `steals ${points.slice(1)} health with each hit`,
  longer_condition: (_, of) => `${of} lasts 33% longer`,
  longer_enchantments: (points) => `enchantments last ${points.slice(1)}% longer`,
  max_energy: (points) => `${points} energy`,
  max_health: (points) => `${points} health`,
  more_damage_taken: (_, of) => `more ${of} damage taken`,
  // https://wiki.guildwars.com/wiki/Of_the_Profession: it does nothing if there are as many ranks already
  ranks: (points, of) =>
    of.startsWith("primary attribute") ? `at least rank ${points.slice(1)} in the ${of}` : of && !of.includes("attribute") ? `${points} ${of}` : `${points} to ${of ? `the ${of}` : "all attributes"}`,
  shorter_condition: (_, of) => `${of} 20% shorter`,
  shorter_hexes: (points) => `hexes ${points.slice(1)}% shorter`,
};

/** These are a chance to halve the time, and not a part of it: https://wiki.guildwars.com/wiki/Halves_casting_time */
const HALVES: Record<string, string> = {
  faster_casting: "halves casting time",
  faster_recharge: "halves recharge",
};

function wordsOf(given: Given): string {
  const of = given.of?.join(" and ") ?? "";
  const pieces = given.pieces && Object.values(given.pieces);
  const range = pieces && `+${Math.min(...pieces)} to ${Math.max(...pieces)}`;
  const points = given.amount === null ? (range ?? "") : signed(given.amount);
  const halves = HALVES[given.what];
  let words = given.text ?? given.what.replaceAll("_", " ");
  if (halves) {
    const which = of.includes("attribute") ? " of skills of its attribute" : of && ` of ${of} skills`;
    words = `${halves}${which} (${given.chance ?? given.amount}% chance)`;
  } else if (given.text === undefined || given.what !== "other") words = EFFECTS[given.what]?.(points, of) ?? words;
  const more = [
    given.against && `against ${given.against}`,
    given.onlyIf,
    !halves && given.chance && `(${given.chance}% chance)`,
  ];
  return [words, ...more].filter(Boolean).join(" ");
}

/** What a weapon does without upgrades. */
export function wordsOfWeapon(weapon: Weapon): string {
  const words = [
    weapon.damage && `${weapon.damage[0]} to ${weapon.damage[1]} damage`,
    weapon.attackTime && `one attack in ${weapon.attackTime} s`,
    weapon.armor && `+${weapon.armor} armor`,
    weapon.energy && `+${weapon.energy} energy`,
    weapon.fasterRecharge && `${weapon.fasterRecharge}% chance to halve the recharge of skills of its attribute`,
  ];
  return words.filter(Boolean).join(", ");
}

/** "wand and focus" */
export function wordsOfSet({ main, off }: { main: Held | null; off: Held | null }): string {
  const names = [main, off].flatMap((it) => (it ? it.weapon : []));
  return names.join(" and ") || "nothing";
}

/** "Mesmer / Ritualist" */
export const professionsOf = ({ profession, secondary }: { profession: string; secondary?: string | null }) =>
  secondary ? `${capital(profession)} / ${capital(secondary)}` : capital(profession);

/** "16 Domination, 10 Inspiration", only those that the member has put points into. */
export function ranksOf(member: Member, { ranks }: Numbers): string {
  return Object.keys(member.points)
    .filter((it) => member.points[it]! > 0 && ranks[it])
    .sort((a, b) => ranks[b]!.total - ranks[a]!.total)
    .map((it) => `${ranks[it]!.total} ${it.replace(/ (?:Magic|Prayers|Mastery|Arts|Power)$/, "")}`)
    .join(", ");
}

/** "Shaman's, Superior Vigor": what is on most pieces, and without the runes that are seen in the ranks. */
export function armorOf(game: Game, { armor }: Member): string {
  const nameOf = (mod: string | null) => (mod ? game.upgrades.get(mod)?.name : undefined);
  const each = (names: (string | undefined)[]) => [...new Set(names.filter((it) => it !== undefined))];
  const insignias = each(PIECES.map((it) => nameOf(armor[it].insignia)));
  const runes = each(PIECES.map((it) => nameOf(armor[it].rune))).filter((it) => it.endsWith("Vigor"));
  return [...insignias, ...runes].join(", ");
}

/** When the player of the simulation takes another weapon set: gw-engine, tactics/swaps.rs. */
export const WORDS_OF_USE: Record<Use, string> = {
  spells: "Casting spells",
  enchantments: "Casting enchantments",
  low_energy: "A skill that costs more energy than there is",
  danger: "Less than half of the health, until it is back at three quarters",
  out_of_reach: "A foe that is hard to reach, because it keeps moving or you are crippled",
};

const KINDS: [part: string, kind: string][] = [
  ["enchantment", "Enchantment"],
  ["hex", "Hex"],
  ["shout", "Shout"],
  ["chant", "Chant"],
  ["echo", "Echo"],
  ["stance", "Stance"],
  ["weapon spell", "Weapon spell"],
  ["ritual", "Spirit"],
  ["ward", "Ward"],
  ["well", "Well"],
  ["preparation", "Preparation"],
  ["glyph", "Glyph"],
  ["form", "Form"],
  ["item spell", "Item"],
];

/** What kind of effect somebody had on. Only skills that can be put on a bar are known. */
export function kindOfEffect(game: Game, { skill, condition }: { skill: number; condition: string | null }): string {
  if (condition) return "Condition";
  if (game.consumables.has(skill)) return "Consumable";
  const type = game.skills.get(skill)?.type;
  return KINDS.find(([part]) => type?.includes(part))?.[1] ?? "Other";
}

/** Without repeating a name that says it already. */
export function wordsOfUpgrade(upgrade: Upgrade): string {
  const { gives } = upgrade;
  const armor = gives.filter((it) => it.what === "armor" && it.onlyIf?.startsWith("with "));
  // "with 1 spirit", "with 2 spirits" and so on add up
  if (armor.length > 1 && armor.length === gives.length) {
    return `${wordsOf(armor[0]!)}, again ${armor.slice(1).map((it) => it.onlyIf).join(", ")}`;
  }
  return gives.map(wordsOf).join(", ");
}

export function wordsOfConsumable({ gives }: Consumable): string {
  return gives.map((it) => EFFECTS[it.what]?.(signed(it.amount), it.of ?? "") ?? it.what.replaceAll("_", " ")).join(", ");
}

/** `LEGIONNAIRE_SUMMONING_CRYSTAL` as "Legionnaire Summoning Crystal". */
export function nameOfStone(item: string): string {
  const words = item.toLowerCase().replace("artic_", "arctic_").split("_").filter(Boolean);
  const name = words.map((it) => it.charAt(0).toUpperCase() + it.slice(1)).join(" ");
  return name.endsWith(" Summon") ? `${name}ing Stone` : name;
}
