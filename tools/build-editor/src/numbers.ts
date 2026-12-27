// What a member of the team has with everything that it wears, holds and has eaten, and what the simulation is told about it.

import type { Animal, Basics, Consumable, Evolution, Facts, Given, Profession, Side, Skill, Upgrade, Weapon } from "./facts";
import { PIECES, USUAL_PET, withSet, type Held, type Member, type Piece, type Team } from "./team";

/** Numbers of kinds of items in the game: gw-data, item_types.rs. */
const KIND_OF_PIECE: Record<Piece, number> = { feet: 4, chest: 7, hands: 13, head: 16, legs: 19 };
const KIND_OF_WEAPON: Record<string, number> = {
  axe: 2,
  bow: 5,
  daggers: 32,
  focus: 12,
  hammer: 15,
  scythe: 35,
  shield: 24,
  spear: 36,
  staff: 26,
  sword: 27,
  wand: 22,
};

/** A number and all that it is made of. */
export interface Sum {
  total: number;
  parts: { from: string; points: number }[];
}

export interface Numbers {
  ranks: Record<string, Sum>;
  health: Sum;
  energy: Sum;
  energyArrows: Sum;
  /** Against everything, and on every piece. What only counts at times is not in it. */
  armor: Sum;
}

/** What the pet of a member is like. */
export interface PetNumbers {
  animal: Animal;
  evolution: Evolution;
  health: number;
  damageType: string;
}

export class Game {
  readonly professions: Map<string, Profession>;
  readonly skills: Map<number, Skill>;
  readonly upgrades: Map<string, Upgrade>;
  readonly weapons: Map<string, Weapon>;
  readonly consumables: Map<number, Consumable>;
  readonly attributeIds: Map<string, number>;
  readonly basics: Basics;

  constructor(readonly facts: Facts) {
    this.basics = facts.basics;
    this.professions = new Map(facts.professions.map((it) => [it.name, it]));
    this.skills = new Map(facts.skills.map((it) => [it.id, it]));
    this.upgrades = new Map(facts.upgrades.map((it) => [it.mod, it]));
    this.weapons = new Map(facts.weapons.map((it) => [it.name, it]));
    this.consumables = new Map(facts.consumables.map((it) => [it.effect, it]));
    this.attributeIds = new Map(facts.professions.flatMap((it) => it.attributes.map((own) => [own.name, own.id])));
  }

  profession(name: string): Profession {
    return this.professions.get(name) ?? this.facts.professions[0]!;
  }

  /** The attributes of both professions. The primary one of the second profession is not among them. */
  attributesOf(member: Member): string[] {
    const own = this.profession(member.profession).attributes;
    const second = member.secondary ? this.profession(member.secondary).attributes : [];
    return [...own, ...second.filter((it) => !it.isPrimary)].map((it) => it.name);
  }

  /** What all ranks up to this one cost. */
  costOf(rank: number): number {
    const { costs } = this.basics;
    return costs[Math.min(Math.max(rank, 0), costs.length - 1)]!;
  }

  pointsUsed({ points }: Pick<Member, "points">): number {
    return Object.values(points).reduce((sum, rank) => sum + this.costOf(rank), 0);
  }

  skillName(id: number): string {
    return this.skills.get(id)?.name ?? this.facts.skillNames[id] ?? `Skill ${id}`;
  }

  /** The attributes that a weapon of this kind can need. */
  attributesFor(weapon: Weapon): string[] {
    return weapon.attributes.map((it) => it.name);
  }

  /** Without the anniversary weapons, which not everybody has. */
  usualAttributesFor(weapon: Weapon): string[] {
    return weapon.attributes.filter((it) => !it.isAnniversary).map((it) => it.name);
  }

  /** All upgrades of a kind that fit on this weapon. */
  upgradesFor(weapon: Weapon, kind: Upgrade["kind"]): Upgrade[] {
    const isMartial = !["wand", "staff", "focus", "shield"].includes(weapon.kind);
    const fits = (it: Upgrade) => it.fits.includes(weapon.kind) || (isMartial && it.fits.includes("martial weapon"));
    return this.facts.upgrades.filter((it) => it.kind === kind && fits(it));
  }

  /** All that a member wears and holds, with where it is. */
  private upgradesOf(member: Member): { upgrade: Upgrade; piece: Piece | null }[] {
    const worn = PIECES.flatMap((piece) => {
      const { insignia, rune } = member.armor[piece];
      return [insignia, rune].map((mod) => ({ mod, piece: piece as Piece | null }));
    });
    const held = [member.main, member.off].flatMap((it) => (it ? modsOf(it).map((mod) => ({ mod, piece: null })) : []));
    return [...worn, ...held].flatMap(({ mod, piece }) => {
      const upgrade = mod ? this.upgrades.get(mod) : undefined;
      return upgrade ? [{ upgrade, piece }] : [];
    });
  }

  /** The headgear of heroes goes by the rune on it: https://wiki.guildwars.com/wiki/Attribute */
  headgearOf(member: Member): string | null {
    if (member.hero === null) return member.headgear;
    const rune = this.upgrades.get(member.armor.head.rune ?? "");
    return rune?.gives.find((it) => it.what === "ranks")?.of?.[0] ?? null;
  }

  /** What the member has from consumables of this kind. Food is only for the player. */
  private eaten(team: Team, member: Member, what: string): Sum["parts"] {
    return team.consumables.flatMap((effect) => {
      const used = this.consumables.get(effect);
      if (!used || (!used.wholeParty && member.hero !== null)) return [];
      return used.gives.filter((it) => it.what === what).map((it) => ({ from: used.item, points: it.amount }));
    });
  }

  numbers(team: Team, member: Member): Numbers {
    const worn = this.upgradesOf(member);
    const profession = this.profession(member.profession);
    /** Always there, and not only at times. */
    const always = (what: string) => {
      const parts: Sum["parts"] = [];
      let best: Sum["parts"][number] | null = null;
      for (const { upgrade, piece } of worn) {
        for (const given of upgrade.gives.filter((it) => it.what === what && isAlways(it))) {
          const part = { from: upgrade.name, points: amountOn(given, piece) };
          if (!given.once) parts.push(part);
          else if (!best || part.points > best.points) best = part;
        }
      }
      return best ? [...parts, best] : parts;
    };

    const ranks: Numbers["ranks"] = {};
    const own = this.attributesOf(member);
    const headgear = this.headgearOf(member);
    for (const name of own) {
      const parts: Sum["parts"] = [{ from: "Points", points: member.points[name] ?? 0 }];
      const runes = worn.flatMap(({ upgrade }) =>
        upgrade.gives
          .filter((it) => upgrade.kind === "runes" && it.what === "ranks" && it.of?.includes(name))
          .map((it) => ({ from: upgrade.name, points: it.amount ?? 0 })),
      );
      const best = runes.sort((a, b) => b.points - a.points)[0];
      if (best) parts.push(best);
      if (headgear === name) parts.push({ from: "Headgear", points: 1 });
      parts.push(...this.eaten(team, member, "ranks"));
      ranks[name] = sum(parts, this.basics.highestRank);
    }
    // "of the Necromancer" gives 5 ranks in Soul Reaping to whoever has fewer. Food adds nothing to them, as recordings show
    for (const { upgrade } of worn.filter((it) => it.upgrade.kind === "suffixes")) {
      const given = upgrade.gives.find((it) => it.what === "ranks" && isAlways(it));
      const of = this.professions.get(upgrade.name.replace("of the ", "").toLowerCase());
      const name = of?.attributes.find((it) => it.isPrimary)?.name;
      if (given?.amount && name && (ranks[name]?.total ?? 0) < given.amount) {
        ranks[name] = sum([{ from: capital(upgrade.name), points: given.amount }]);
      }
    }

    const armorName = "Armor of the profession";
    const { basics } = this;
    const blessings = member.hero === null ? basics.blessings.filter((it) => team.blessings.includes(it.side)) : [];
    const health = [
      { from: "Level 20", points: basics.health },
      { from: armorName, points: profession.health },
      ...always("health"),
      ...this.eaten(team, member, "max_health"),
      ...blessings.map((it) => ({ from: blessingName(it.side), points: it.health })),
    ];
    const energy = [
      { from: "Everybody", points: basics.energy },
      { from: armorName, points: profession.energy },
      { from: "Energy Storage", points: basics.energyOfStorage * (ranks["Energy Storage"]?.total ?? 0) },
      ...this.energyOfItems(member, ranks),
      ...always("energy"),
      ...this.eaten(team, member, "max_energy"),
    ];
    const energyArrows = [
      { from: "Everybody", points: basics.energyArrows },
      { from: armorName, points: profession.energyArrows },
      ...always("energy_regeneration"),
    ];
    const shield = member.off && this.weapons.get(member.off.weapon);
    const armor = [
      { from: armorName, points: profession.armor },
      ...(shield?.armor ? [{ from: "Shield", points: this.worth(shield, member.off!, ranks).armor ?? 0 }] : []),
      ...always("armor"),
      ...this.eaten(team, member, "armor"),
    ];
    return { ranks, health: sum(health), energy: sum(energy), energyArrows: sum(energyArrows), armor: sum(armor) };
  }

  /** What staves and focus items have by themselves. */
  private energyOfItems(member: Member, ranks: Numbers["ranks"]): Sum["parts"] {
    return [member.main, member.off].flatMap((held) => {
      const weapon = held && this.weapons.get(held.weapon);
      const energy = weapon && this.worth(weapon, held, ranks).energy;
      return energy ? [{ from: capital(weapon.name), points: energy }] : [];
    });
  }

  /** What it does and gives by itself in the hands of somebody with these ranks: https://wiki.guildwars.com/wiki/Requirement */
  worth(weapon: Weapon, held: Held, ranks: Numbers["ranks"]): Weapon["withoutRank"] {
    const { damage, armor, energy, withoutRank: less } = weapon;
    if (this.canUse(held, ranks)) return { damage, armor, energy };
    return { damage: less.damage ?? damage, armor: less.armor ?? armor, energy: less.energy ?? energy };
  }

  canUse(held: Held, ranks: Numbers["ranks"]): boolean {
    return !held.attribute || (ranks[held.attribute]?.total ?? 0) >= held.needs;
  }

  /** `null` for a member without any skill for one. */
  petOf(member: Member): PetNumbers | null {
    if (!member.skills.some((id) => this.skills.get(id)?.needsPet)) return null;
    const named = <T extends { name: string }>(all: T[], name: string, usual: string) =>
      (all.find((it) => it.name === name) ?? all.find((it) => it.name === usual))!;
    const animal = named(this.facts.animals, member.pet.kind, USUAL_PET.kind);
    const evolution = named(this.facts.evolutions, member.pet.evolution, USUAL_PET.evolution);
    return {
      animal,
      evolution,
      // https://wiki.guildwars.com/wiki/Animal_companion: a pet of level 20 has as much as its master without armor
      health: this.basics.health + evolution.health,
      damageType: (evolution.name === "Dire" && animal.damageTypeIfDire) || animal.damageType,
    };
  }

  /** The rank that a skill of this member goes by. */
  rankFor(attribute: string | null | undefined, numbers: Numbers, team: Team): number {
    if (!attribute) return 0;
    return numbers.ranks[attribute]?.total ?? team.titles[attribute] ?? 0;
  }

  /** A party file for `mcp simulate --party`, see crates/gw-simulate/src/team.rs. */
  partyFile(team: Team): object {
    return {
      consumables: team.consumables,
      endless: this.basics.blessings.filter((it) => team.blessings.includes(it.side)).map((it) => it.effect),
      stones: team.stones,
      members: team.members.map((member) => {
        const ofWeapon = this.numbers(team, { ...member, main: null, off: null }).energy.total;
        const pet = this.petOf(member);
        return {
          hero: member.hero,
          profession: member.profession,
          secondary: member.secondary,
          skills: member.skills,
          ...this.withWeapons(team, member),
          energy_without_weapon: Math.max(0, ofWeapon),
          ...(pet ? { pet: { kind: pet.animal.name, evolution: pet.evolution.name } } : {}),
          other_sets: member.otherSets.map(({ uses, skills }, at) => ({
            ...this.withWeapons(team, withSet(member, at + 1)),
            uses,
            skills: skills.filter((id) => member.skills.includes(id)),
          })),
        };
      }),
    };
  }

  /** All that can be different with another weapon set. */
  private withWeapons(team: Team, member: Member): object {
    const numbers = this.numbers(team, member);
    const ranks = Object.entries(numbers.ranks).map(([name, rank]) => [name, rank.total] as const);
    const main = member.main && this.weapons.get(member.main.weapon);
    return {
      ranks: { ...Object.fromEntries(ranks.filter(([, rank]) => rank > 0)), ...team.titles },
      health: Math.max(1, numbers.health.total),
      energy: Math.max(0, numbers.energy.total),
      bow: main?.kind === "bow" ? main.name : null,
      worn: this.worn(member),
    };
  }

  private worn(member: Member): object[] {
    const item = (kind: number, mods: (string | null)[], first: string, more: object) => {
      const upgrades = mods.flatMap((mod) => (mod ? (this.upgrades.get(mod) ?? []) : []));
      // Each mod of the game has 8 digits, or twice as many
      const digits = upgrades.map((it) => it.digits.padEnd(Math.ceil(it.digits.length / 8) * 8, "0"));
      return { model: 0, kind, sets: 1, upgrades: upgrades.map((it) => it.mod), mods: first + digits.join(""), ...more };
    };
    const armor = PIECES.map((piece) => {
      const { insignia, rune } = member.armor[piece];
      return item(KIND_OF_PIECE[piece], [insignia, rune], "", {});
    });
    const held = [member.main, member.off].flatMap((it) => {
      const weapon = it && this.weapons.get(it.weapon);
      if (!it || !weapon) return [];
      const id = it.attribute ? this.attributeIds.get(it.attribute) : undefined;
      // GWA2.au3: GetItemReq and GetItemAttribute
      const needs = id === undefined ? "" : `${hex(it.needs)}${hex(id)}9827`;
      return [
        item(KIND_OF_WEAPON[weapon.kind] ?? 0, [...modsOf(it), this.ownMod(it, weapon)], needs, {
          ...(weapon.damage ? { damage: weapon.damage } : {}),
          ...(weapon.armor ? { shield: weapon.armor } : {}),
          ...(id === undefined ? {} : { needs: it.needs }),
          customised: it.customised,
        }),
      ];
    });
    return [...armor, ...held];
  }

  /** Staves can halve the recharge of the skills of their attribute: https://wiki.guildwars.com/wiki/Staff */
  ownMod(held: Held, weapon: Weapon): string | null {
    if (!weapon.fasterRecharge || !held.attribute) return null;
    const isIt = (it: Given) => it.what === "faster_recharge" && it.of?.[0] === held.attribute;
    return this.facts.upgrades.find((it) => it.kind === "inherent" && it.gives.some(isIt))?.mod ?? null;
  }
}

const hex = (number: number) => number.toString(16).toUpperCase().padStart(2, "0");

export const modsOf = (held: Held) => [held.prefix, held.suffix, held.inscription, held.inherent];

const isAlways = (given: Given) => !given.onlyIf && !given.chance && !given.against;

const amountOn = (given: Given, piece: Piece | null) => given.amount ?? (piece ? (given.pieces?.[piece] ?? 0) : 0);

function sum(parts: Sum["parts"], most = Infinity): Sum {
  const own = parts.filter((it) => it.points !== 0);
  return { total: Math.min(most, own.reduce((all, it) => all + it.points, 0)), parts: own };
}

export const blessingName = (side: Side) => `Blessing of the ${side === "kurzick" ? "Kurzicks" : "Luxons"}`;

export const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
